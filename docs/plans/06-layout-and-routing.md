# 06 · Layout and routing

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [04](04-erd-parser.md) · Used by: [07](07-scene.md), [12](12-arranging.md), [13](13-diagram-list.md)

## Goal

Given the size of every entity, decide where each one goes and which way each relationship's line runs. This covers the automatic **Layout**, a layout arranged by hand, and finding free space. It is geometry only, with nothing drawn yet.

## Starting point

`erd::parse` gives entities and relationships as indices. `kei::Positions` holds positions made by hand if step 05 is done. If not, define that type here as step 05 describes it.

| File | Change |
|---|---|
| `src/layout.rs` **(new)** | `pairs`, `arrange`, `free_spot`, `positions` |
| `src/route.rs` **(new)** | `route` |
| `Cargo.toml` | Add `elkrs = "0.1.1"`, and `elkrs = { opt-level = 3 }` under `[profile.dev.package]` |

`elkrs` is a Rust port of the Eclipse Layout Kernel under Apache-2.0. On generated diagrams it was faster than the alternative `dagre` crate, and it packs groups that are not connected into a balanced shape instead of one long column:

| Entities | `elkrs`, release build | `elkrs`, light optimisation | `dagre`, light optimisation |
|---|---|---|---|
| 100 | 8 ms | 12 ms | 94 ms |
| 300 | 20 ms | 65 ms | 549 ms |

It is a young crate, so only `arrange` calls it, and `arrange` still returns a usable result if it fails.

## Design

### 1. Pairs

`pairs(&Erd) -> Vec<(usize, usize)>` gives a pair (one side, many side) per relationship, so the entity that others refer to stands on the left. For `>`, that is `(to, from)`. For `<`, `-` and `<>`, it is `(from, to)`.

### 2. Automatic layout

*Compiled*, with its tests below. `Point`, `Size` and `Bounds` are gpui's, with `f32`.

```rust
/// Positions for `sizes`, given `pairs` of (one side, many side) as indices into it.
pub fn arrange(sizes: &[Size<f32>], pairs: &[(usize, usize)]) -> Vec<Point<f32>> {
    let graph = json!({
        "id": "root",
        "layoutOptions": {
            "elk.algorithm": "layered", "elk.direction": "RIGHT", "elk.aspectRatio": "1.6",
            "elk.spacing.nodeNode": "40", "elk.layered.spacing.nodeNodeBetweenLayers": "100",
            "elk.spacing.componentComponent": "80", "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
        },
        "children": sizes.iter().enumerate()
            .map(|(i, s)| json!({"id": i.to_string(), "width": s.width, "height": s.height}))
            .collect::<Vec<_>>(),
        "edges": pairs.iter().enumerate()
            .map(|(i, (one, many))| json!({"id": format!("e{i}"), "sources": [one.to_string()], "targets": [many.to_string()]}))
            .collect::<Vec<_>>(),
    });
    let placed = std::panic::catch_unwind(|| elkrs::create_elk().layout_json(&graph.to_string()));
    let read = |out: Value| -> Option<Vec<Point<f32>>> {
        out["children"].as_array()?.iter()
            .map(|c| Some(point(c["x"].as_f64()? as f32, c["y"].as_f64()? as f32)))
            .collect()
    };
    match placed {
        Ok(Ok(out)) => read(out).filter(|placed| placed.len() == sizes.len()),
        _ => None,
    }
    .unwrap_or_else(|| rows(sizes))
}
```

`NODES_AND_EDGES` keeps the order of the code where it can, so a small edit moves little. `rows` places the entities in plain rows, 40 units apart.

### 3. Free space

`free_spot(size, near, taken) -> Point<f32>` returns the closest position to `near` at which a box of that size stays 40 units away from every box in `taken`. The best spot is either `near` itself or lines up with the edge of some box, so these are the only candidates:

```rust
let xs = std::iter::once(near.x).chain(taken.iter().flat_map(|b| [b.right() + GAP, b.left() - GAP - size.width]));
let ys = std::iter::once(near.y).chain(taken.iter().flat_map(|b| [b.bottom() + GAP, b.top() - GAP - size.height]));
```

Take the combination closest to `near` that fits. One pass that remembers the best so far gives the same result as sorting them all, and is more than ten times as fast with 300 boxes.

### 4. Both kinds of layout

```rust
/// Where every entity of a diagram goes. `names` and `sizes` are in the order of `Erd::entities`.
pub fn positions(names: &[&str], sizes: &[Size<f32>], pairs: &[(usize, usize)], manual: Option<&Positions>) -> Vec<Point<f32>>
```

- `manual` is `None`: the result of `arrange`.
- Otherwise, entities with a stored position get exactly that one. The others are placed one by one with `free_spot`, starting 100 units to the right of the first entity they have a relationship with that already has a place. Without such an entity, start to the right of everything.
- Stored positions of entities that are no longer in the code are ignored here. Step 12 decides when to forget them.

### 5. Lines

`route(a, ay, b, by)` returns the corners of a line between two boxes. `a` is the "one" side of the pair from `pairs`, and `ay` and `by` are the heights of the connected rows. The upright part always stands next to `a`, so that all lines to one entity share a trunk. This was chosen while drawing the approved design, because it looks much calmer than a line in the middle. It is cheap enough to run on every frame of a drag. *Compiled.*

```rust
const STUB: f32 = 24.;
const TRUNK: f32 = 26.;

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
```

An entity related to itself falls into the last case and gets a loop on its right side. Lines may cross entities that stand between them, as this step does not route around obstacles.

## Tests

| Function | Setup | Expected |
|---|---|---|
| `pairs` | One relationship of each cardinality | The pairs described above |
| `arrange` | 4 sizes; pairs 0→1, 1→2, 0→2 and 2→2 | No overlaps; entity 0 is left of 1, and 1 is left of 2; a second call gives the same result |
| `arrange` | Nothing; one entity; four without relationships | Empty; one position; no overlaps |
| `arrange` | A pair with an index that does not exist | The plain rows |
| `free_spot` | One 100 × 100 box at the origin; size 50 × 50; near (500, 0), then near (60, 10) | (500, 0), then (140, 10) |
| `positions` | Two stored entities and a new one related to the first | The stored ones are exact; the new one overlaps nothing |
| `route` | Box b to the right, to the left, below, at the same height, and the same box | 4 corners from right to left side; mirrored; around the right; a straight line; a loop |
| `route` | The same box a, with b at two different distances | The upright parts have the same x |

Run `cargo test layout` and `cargo test route`.

## Done when

- The sample ERD is arranged without overlaps and gives the same result every time.
- A failure inside `elkrs` never reaches the user.
- `positions` keeps every stored position exactly.
