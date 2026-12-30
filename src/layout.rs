//! Where the entities of a diagram go, and where a box still fits.
//!
//! All numbers are canvas units, and a position is the one of a box's top left corner.

use std::panic::catch_unwind;

use gpui_kit::{Bounds, Point, Size, bounds, point};
use serde_json::{Value, json};

use crate::{
    erd::{Cardinality, Erd, Relationship},
    kei::Positions,
};

/// The least distance between two boxes.
const GAP: f32 = 40.;
/// The distance between two entities that a relationship joins, with room for its line.
const LINE_GAP: f32 = 100.;

/// The two entities of every relationship, as (one side, many side). The entity that others refer
/// to comes first, and so stands on the left.
pub fn pairs(erd: &Erd) -> Vec<(usize, usize)> {
    let pair = |relationship: &Relationship| {
        let (from, to) = (relationship.from.entity, relationship.to.entity);
        match relationship.cardinality {
            Cardinality::ManyToOne => (to, from),
            Cardinality::OneToMany | Cardinality::OneToOne | Cardinality::ManyToMany => (from, to),
        }
    };
    erd.relationships.iter().map(pair).collect()
}

/// Where every entity of a diagram goes. `names` and `sizes` are in the order of `Erd::entities`.
///
/// Without `manual`, the layout is automatic. Otherwise, entities with a stored position keep
/// exactly that one, and only the others are placed where there is room.
pub fn positions(
    names: &[&str],
    sizes: &[Size<f32>],
    pairs: &[(usize, usize)],
    manual: Option<&Positions>,
) -> Vec<Point<f32>> {
    let Some(manual) = manual else {
        return arrange(sizes, pairs);
    };
    let mut placed =
        names.iter().zip(sizes).map(|(&name, &size)| Some(bounds(*manual.get(name)?, size))).collect::<Vec<_>>();
    for (entity, &size) in sizes.iter().enumerate() {
        if placed[entity].is_some() {
            continue;
        }
        let related = pairs.iter().find_map(|&(one, many)| match entity {
            _ if entity == one => placed[many],
            _ if entity == many => placed[one],
            _ => None,
        });
        let taken = placed.iter().flatten().copied().collect::<Vec<_>>();
        let beside = related.or_else(|| taken.iter().copied().reduce(|all, next| all.union(&next)));
        let near = beside.map_or_else(Point::default, |b| point(b.right() + LINE_GAP, b.top()));
        placed[entity] = Some(bounds(free_spot(size, near, &taken), size));
    }
    placed.into_iter().flatten().map(|b| b.origin).collect()
}

/// If exactly one stored name is no longer in the code and exactly one name has no position, the new
/// name takes over the old one's position. Returns the old and the new name if that happened.
pub fn adopt(manual: &mut Positions, names: &[&str]) -> Option<(String, String)> {
    let stored = manual.keys().map(String::as_str).collect::<Vec<_>>();
    let (old, new) = renamed(&stored, names)?;
    rename(manual, &old, &new);
    Some((old, new))
}

/// The old and the new name of an entity, if the only difference between two lists of names is that
/// one is gone and another one is new.
pub fn renamed(before: &[&str], after: &[&str]) -> Option<(String, String)> {
    let only = |names: &[&str], others: &[&str]| {
        let mut missing = names.iter().filter(|name| !others.contains(name));
        missing.next().filter(|_| missing.next().is_none()).map(|name| name.to_string())
    };
    Some((only(before, after)?, only(after, before)?))
}

/// Gives the position of `old` to `new`, if there is one.
pub fn rename(manual: &mut Positions, old: &str, new: &str) {
    if let Some(at) = manual.remove(old) {
        manual.insert(new.into(), at);
    }
}

/// Positions for `sizes`, given `pairs` of (one side, many side) as indices into it. They are
/// always the same for the same input, and whole numbers, so that they are readable in a file.
pub fn arrange(sizes: &[Size<f32>], pairs: &[(usize, usize)]) -> Vec<Point<f32>> {
    let graph = json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered",
            "elk.direction": "RIGHT",
            "elk.aspectRatio": "1.6",
            "elk.spacing.nodeNode": GAP.to_string(),
            "elk.layered.spacing.nodeNodeBetweenLayers": LINE_GAP.to_string(),
            "elk.spacing.componentComponent": "80",
            // Follows the order of the code where it can, so that a small edit moves little.
            "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
        },
        "children": sizes.iter().enumerate()
            .map(|(i, size)| json!({"id": i.to_string(), "width": size.width, "height": size.height}))
            .collect::<Vec<_>>(),
        "edges": pairs.iter().enumerate()
            .map(|(i, (one, many))| json!({
                "id": format!("e{i}"), "sources": [one.to_string()], "targets": [many.to_string()],
            }))
            .collect::<Vec<_>>(),
    });
    let read = |out: Value| -> Option<Vec<Point<f32>>> {
        let position =
            |child: &Value| Some(point(child["x"].as_f64()?.round() as f32, child["y"].as_f64()?.round() as f32));
        out["children"].as_array()?.iter().map(position).collect()
    };
    // `elkrs` is young, so neither an error nor a panic in it may cost the user the diagram.
    match catch_unwind(|| elkrs::create_elk().layout_json(&graph.to_string())) {
        Ok(Ok(out)) => read(out).filter(|placed| placed.len() == sizes.len()),
        _ => None,
    }
    .unwrap_or_else(|| rows(sizes))
}

/// Plain rows of equally many boxes, for when nothing better works.
fn rows(sizes: &[Size<f32>]) -> Vec<Point<f32>> {
    let per_row = (sizes.len() as f32).sqrt().ceil().max(1.) as usize;
    let mut placed = Vec::with_capacity(sizes.len());
    let mut y = 0.;
    for row in sizes.chunks(per_row) {
        let mut x = 0.;
        for size in row {
            placed.push(point(x, y));
            x += size.width + GAP;
        }
        y += row.iter().map(|size| size.height).fold(0., f32::max) + GAP;
    }
    placed
}

/// The position closest to `near` where a box of this `size` keeps its distance from all `taken`.
pub fn free_spot(size: Size<f32>, near: Point<f32>, taken: &[Bounds<f32>]) -> Point<f32> {
    // Where the box is just far enough from `b`, on each side of it.
    let left = |b: &Bounds<f32>| b.left() - GAP - size.width;
    let right = |b: &Bounds<f32>| b.right() + GAP;
    let above = |b: &Bounds<f32>| b.top() - GAP - size.height;
    let below = |b: &Bounds<f32>| b.bottom() + GAP;
    // Compares with the very numbers that the candidates are made of, so rounding does no harm.
    let fits = |at: Point<f32>| {
        taken.iter().all(|b| at.x <= left(b) || at.x >= right(b) || at.y <= above(b) || at.y >= below(b))
    };

    // The best spot is `near` itself or lines up with the edge of some box.
    let xs = std::iter::once(near.x).chain(taken.iter().flat_map(|b| [right(b), left(b)]));
    let ys = std::iter::once(near.y).chain(taken.iter().flat_map(|b| [below(b), above(b)])).collect::<Vec<_>>();
    let mut best = None;
    for at in xs.flat_map(|x| ys.iter().map(move |&y| point(x, y))) {
        let distance = (at.x - near.x).hypot(at.y - near.y);
        if best.is_none_or(|(least, _)| distance < least) && fits(at) {
            best = Some((distance, at));
        }
    }
    best.map_or(near, |(_, at)| at)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Point, Size, bounds, point, size};

    use super::{adopt, arrange, free_spot, pairs, positions, renamed, rows};
    use crate::{erd, kei};

    const EXAMPLE: &str = include_str!("../assets/samples/example.kei");
    const GAME_PLANNER: &str = include_str!("../assets/samples/game-planner.eraserdiagram");

    fn boxes(positions: &[Point<f32>], sizes: &[Size<f32>]) -> Vec<Bounds<f32>> {
        assert_eq!(positions.len(), sizes.len());
        positions.iter().zip(sizes).map(|(&at, &size)| bounds(at, size)).collect()
    }

    fn assert_no_overlaps(boxes: &[Bounds<f32>]) {
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[..i] {
                assert!(!a.intersects(b), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn pairs_start_with_the_one_side() {
        let erd = erd::parse("a > b\na < b\na - b\na <> b\n");
        assert_eq!(pairs(&erd), [(1, 0), (0, 1), (0, 1), (0, 1)]);
    }

    #[test]
    fn arranges_from_left_to_right() {
        let sizes = [size(100., 80.), size(160., 200.), size(120., 40.), size(90., 300.)];
        let related = [(0, 1), (1, 2), (0, 2), (2, 2)];
        let placed = arrange(&sizes, &related);
        let boxes = boxes(&placed, &sizes);
        assert_no_overlaps(&boxes);
        assert!(boxes[0].right() < boxes[1].left() && boxes[1].right() < boxes[2].left(), "{boxes:?}");
        assert_eq!(arrange(&sizes, &related), placed);
    }

    #[test]
    fn arranges_without_relationships() {
        assert_eq!(arrange(&[], &[]), []);
        assert_eq!(arrange(&[size(100., 80.)], &[]).len(), 1);
        let sizes = [size(100., 80.), size(160., 200.), size(120., 40.), size(90., 300.)];
        assert_no_overlaps(&boxes(&arrange(&sizes, &[]), &sizes));
    }

    #[test]
    fn arranges_the_samples() {
        let example = kei::read(EXAMPLE).unwrap();
        let codes = example.diagrams.iter().map(|diagram| diagram.code.as_str()).chain([GAME_PLANNER]);
        for code in codes {
            let erd = erd::parse(code);
            let sizes = erd.entities.iter().map(|entity| size(220., 38. + 26. * entity.attributes.len() as f32));
            let sizes = sizes.collect::<Vec<_>>();
            let placed = arrange(&sizes, &pairs(&erd));
            let boxes = boxes(&placed, &sizes);
            assert_no_overlaps(&boxes);
            for (one, many) in pairs(&erd) {
                assert!(boxes[one].right() < boxes[many].left(), "{one} and {many} of {code}");
            }
            assert_ne!(placed, rows(&sizes));
            assert_eq!(arrange(&sizes, &pairs(&erd)), placed);
        }
    }

    #[test]
    fn falls_back_to_rows() {
        let sizes = [size(100., 80.), size(160., 200.), size(120., 40.)];
        let expected = [point(0., 0.), point(140., 0.), point(0., 240.)];
        assert_eq!(arrange(&sizes, &[(0, 1), (1, 7)]), expected);
        assert_eq!(rows(&[]), []);
    }

    #[test]
    fn finds_the_closest_free_spot() {
        let small = size(50., 50.);
        let taken = [bounds(point(0., 0.), size(100., 100.))];
        assert_eq!(free_spot(small, point(500., 0.), &taken), point(500., 0.));
        assert_eq!(free_spot(small, point(60., 10.), &taken), point(140., 10.));
        assert_eq!(free_spot(small, point(10., -20.), &taken), point(10., -90.));
        assert_eq!(free_spot(small, point(60., 10.), &[]), point(60., 10.));
        // The gap between these two is too narrow.
        let taken = [taken[0], bounds(point(220., 0.), size(100., 100.))];
        assert_eq!(free_spot(small, point(135., 45.), &taken), point(135., 140.));
    }

    #[test]
    fn keeps_stored_positions_and_finds_room_for_the_rest() {
        let names = ["new", "users", "teams", "alone"];
        let sizes = [size(120., 90.), size(100.5, 80.), size(160., 200.), size(70., 70.)];
        let related = [(0, 0), (1, 0), (2, 0)];
        let (users, teams) = (point(-7.3, 1. / 3.), point(200., 10.));
        let manual = [("users", users), ("teams", teams), ("gone", point(0., 0.))];
        let manual = kei::Positions::from(manual.map(|(name, at)| (name.to_string(), at)));

        let placed = positions(&names, &sizes, &related, Some(&manual));
        let boxes = boxes(&placed, &sizes);
        assert_eq!(placed[1..3], [users, teams]);
        assert_no_overlaps(&boxes);
        // `teams` stands in the way to the right of `users`, so the closest spot is above it.
        assert_eq!(placed[0], point(boxes[1].right() + 100., teams.y - 40. - 90.));
        // Nothing is related to `alone`, so it goes to the right of everything.
        assert_eq!(placed[3], point(boxes[2].right() + 100., placed[0].y));
    }

    #[test]
    fn a_new_name_adopts_the_position_of_the_one_that_is_gone() {
        let at = |x: f32| point(x, 0.);
        let stored = |names: &[(&str, f32)]| -> kei::Positions {
            names.iter().map(|&(name, x)| (name.to_string(), at(x))).collect()
        };
        let mut manual = stored(&[("users", 1.), ("teams", 2.), ("plans", 3.)]);
        let before = manual.clone();
        assert_eq!(adopt(&mut manual, &["users", "teams", "plans"]), None);

        // Renamed at once.
        let names = Some(("users".to_string(), "people".to_string()));
        assert_eq!(adopt(&mut manual, &["people", "teams", "plans"]), names);
        assert_eq!(manual, stored(&[("people", 1.), ("teams", 2.), ("plans", 3.)]));

        // Removed first, and another one added later.
        assert_eq!(adopt(&mut manual, &["people", "teams"]), None);
        assert_eq!(manual.len(), 3);
        assert!(adopt(&mut manual, &["people", "teams", "prices"]).is_some());
        assert_eq!(manual, stored(&[("people", 1.), ("teams", 2.), ("prices", 3.)]));

        // Nobody knows which of two it was, or which of two it is now.
        let mut manual = before.clone();
        assert_eq!(adopt(&mut manual, &["users", "prices"]), None);
        assert_eq!(adopt(&mut manual, &["users", "teams", "prices", "orders"]), None);
        assert_eq!(manual, before);
    }

    #[test]
    fn notices_a_new_name() {
        let names = Some(("a".to_string(), "c".to_string()));
        assert_eq!(renamed(&["a", "b"], &["c", "b"]), names);
        assert_eq!(renamed(&["a", "b"], &["b", "c"]), names);
        for after in [&["a", "b"][..], &["b"], &["a", "b", "c"], &["c"], &["c", "d"], &["c", "b", "d"], &[]] {
            assert_eq!(renamed(&["a", "b"], after), None, "{after:?}");
        }
    }

    #[test]
    fn automatic_positions_are_whole() {
        let sizes = [size(100.3, 80.), size(160.7, 200.1), size(120.2, 40.9)];
        let placed = arrange(&sizes, &[(0, 1), (0, 2)]);
        assert_ne!(placed, rows(&sizes));
        assert!(placed.iter().all(|at| at.map(f32::round) == *at), "{placed:?}");
    }

    #[test]
    fn layouts_are_automatic_until_positions_are_stored() {
        let (names, sizes) = (["users", "teams"], [size(100., 80.), size(160., 200.)]);
        assert_eq!(positions(&names, &sizes, &[(0, 1)], None), arrange(&sizes, &[(0, 1)]));
        let placed = positions(&names, &sizes, &[(0, 1)], Some(&kei::Positions::new()));
        assert_eq!(placed, [point(0., 0.), point(200., 0.)]);
    }
}
