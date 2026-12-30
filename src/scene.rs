//! What a diagram looks like: a flat list of shapes that the canvas and the export only paint.
//!
//! All numbers are canvas units. They and the colours come from `design/spec.md`.

use gpui_kit::{AssetSource as _, Bounds, Point, Size, assets::AllAssets, point, size};

use crate::{
    colour::Hex,
    erd::{self, Cardinality, ColourMode, End, Erd, Notation, Relationship, TextSize},
    layout,
    route::route,
    theme::Palette,
};

// An entity with `textSize small`. Its text size multiplies all of these.
const HEADER: f32 = 32.;
const ROW: f32 = 21.;
/// Below the last row.
const FOOT: f32 = 8.;
/// At the sides, and between columns.
const SPACE: f32 = 13.;
const RADIUS: f32 = 9.;
const ICON: f32 = 15.;
const ICON_SPACE: f32 = 6.;
/// How far the name and the icon stand below the middle of the header, which looks more even.
const NAME_DROP: f32 = 1.;

/// The text size of names, and of short texts such as a notice.
const NAME: f32 = 14.;
/// The text size of types and notes, and of the labels in Chen notation.
const DETAIL: f32 = 12.5;
/// Half the height of a capital letter for each unit of text size. The two fonts agree on it.
const HALF_CAPITAL: f32 = 0.35;

// Relationships.
const LINE: f32 = 1.5;
const BEND: f32 = 9.;
/// How far prongs, bars and labels reach out of the box.
const PRONGS: f32 = 11.;
const BAR: f32 = 7.;
const LABEL: f32 = 8.;
/// How far prongs and bars reach to each side of the line.
const SPREAD: f32 = 5.5;
/// How far a label stands above the line.
const LABEL_RISE: f32 = 6.;
/// The height of the loop from a row back to the same row.
const LOOP: f32 = 16.;

/// The outline of the selected entity, and how far it stands outside the border.
const OUTLINE: f32 = 2.;
const OUTLINE_SPACE: f32 = 2.;

const TITLE: f32 = 18.;
/// Between the title and the topmost entity.
const TITLE_SPACE: f32 = 16.;

const NOTICE_HEIGHT: f32 = 66.;
const NOTICE_SPACE: f32 = 43.;
/// The size of a drawing without any shapes.
const EMPTY: Size<f32> = Size { width: 120., height: 60. };

/// How wide text is. The app asks the window's text system; tests use a fixed width per letter.
pub trait Measure {
    fn width(&self, text: &str, font: Font, size: f32) -> f32;
}

/// The families of the two bundled fonts.
pub const TEXT_FONT: &str = "Hanken Grotesk";
pub const MONO_FONT: &str = "Geist Mono";

/// The two bundled fonts, in the weights that the design uses.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Font {
    Text,
    TextSemiBold,
    TextBold,
    Mono,
}

impl Font {
    pub fn family(self) -> &'static str {
        match self {
            Self::Text | Self::TextSemiBold | Self::TextBold => TEXT_FONT,
            Self::Mono => MONO_FONT,
        }
    }

    pub fn weight(self) -> f32 {
        match self {
            Self::Text | Self::Mono => 400.,
            Self::TextSemiBold => 600.,
            Self::TextBold => 700.,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// The border lies inside `bounds`.
    Box { bounds: Bounds<f32>, radius: f32, fill: Option<Hex>, border: Option<(Hex, f32)>, dashed: bool },
    /// The corners between the points are rounded by `radius`, which always fits between them.
    Line { points: Vec<Point<f32>>, radius: f32, colour: Hex, width: f32 },
    /// `at` is the left end of the baseline.
    Text { at: Point<f32>, text: String, font: Font, size: f32, colour: Hex },
    /// `name` is a Lucide icon that exists.
    Icon { bounds: Bounds<f32>, name: String, colour: Hex },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Scene {
    /// Everything, including the title. The diagram's frame goes around this.
    pub bounds: Bounds<f32>,
    /// In painting order: lines, then entities, then the title.
    pub shapes: Vec<Shape>,
    /// In the order of `Erd::entities`, for clicks and drags.
    pub entities: Vec<Bounds<f32>>,
}

/// How large every entity is, in the order of `Erd::entities`.
pub fn sizes(erd: &Erd, measure: &dyn Measure) -> Vec<Size<f32>> {
    erd.entities.iter().map(|entity| Metrics::of(entity, measure).size).collect()
}

/// Draws a diagram. `positions` has one for each of `Erd::entities`, in the same order.
pub fn build(erd: &Erd, positions: &[Point<f32>], palette: &Palette, measure: &dyn Measure) -> Scene {
    let metrics = erd.entities.iter().map(|entity| Metrics::of(entity, measure)).collect::<Vec<_>>();
    let entities =
        positions.iter().zip(&metrics).map(|(&at, metrics)| Bounds::new(at, metrics.size)).collect::<Vec<_>>();
    let mut drawing = Drawing { palette, measure, shapes: Vec::new(), bounds: None };

    for (relationship, pair) in erd.relationships.iter().zip(layout::pairs(erd)) {
        drawing.relationship(relationship, pair, erd.notation, &entities, &metrics);
    }
    for ((entity, metrics), &bounds) in erd.entities.iter().zip(&metrics).zip(&entities) {
        drawing.entity(entity, metrics, bounds);
    }
    if let Some(title) = &erd.title {
        let corner = entities.iter().copied().reduce(|all, next| all.union(&next)).unwrap_or_default().origin;
        drawing.label(point(corner.x, corner.y - TITLE_SPACE), title, Font::TextBold, TITLE, palette.text);
    }
    drawing.finish(entities)
}

/// A box with a short text, for diagram kinds that are not supported yet.
pub fn notice(text: &str, palette: &Palette, measure: &dyn Measure) -> Scene {
    let width = measure.width(text, Font::Text, NAME) + 2. * NOTICE_SPACE;
    let bounds = Bounds::new(Point::default(), size(width, NOTICE_HEIGHT));
    let mut drawing = Drawing { palette, measure, shapes: Vec::new(), bounds: Some(bounds) };
    drawing.shapes.push(Shape::Box {
        bounds,
        radius: RADIUS,
        fill: Some(palette.panel),
        border: Some((palette.border, 1.)),
        dashed: true,
    });
    let at = point(NOTICE_SPACE, baseline(NOTICE_HEIGHT / 2., NAME));
    drawing.text(at, text, Font::Text, NAME, palette.muted);
    drawing.finish(Vec::new())
}

/// The outline around the selected entity, which stands at `bounds`. It is not part of the scene,
/// so that it never appears in an export.
pub fn outline(entity: &erd::Entity, bounds: Bounds<f32>, palette: &Palette) -> Shape {
    let scale = scale(entity.text_size);
    let outside = OUTLINE_SPACE + OUTLINE;
    Shape::Box {
        bounds: bounds.dilate(outside * scale),
        radius: (RADIUS + outside) * scale,
        fill: None,
        border: Some((palette.accent, OUTLINE * scale)),
        dashed: false,
    }
}

/// The point `distance` away from `from`, on the way to `to`. With the radius of a `Shape::Line`, this
/// is where its rounded corner at `from` starts and ends.
pub fn towards(from: Point<f32>, to: Point<f32>, distance: f32) -> Point<f32> {
    let way = to - from;
    from + way * (distance / way.x.hypot(way.y))
}

/// What an entity's text size multiplies all of its measures by.
fn scale(text_size: TextSize) -> f32 {
    match text_size {
        TextSize::Small => 1.,
        TextSize::Medium => 1.25,
        TextSize::Large => 1.5,
    }
}

/// The baseline of text whose capitals have their middle at the height `middle`.
fn baseline(middle: f32, size: f32) -> f32 {
    middle + HALF_CAPITAL * size
}

/// The measures of one entity. `sizes` and `build` both take them from here, so they agree.
struct Metrics {
    size: Size<f32>,
    /// What the text size multiplies everything by.
    scale: f32,
    /// The entity's icon, if there is one with this name.
    icon: Option<String>,
    /// From the entity's left edge to the types.
    types: f32,
}

impl Metrics {
    fn of(entity: &erd::Entity, measure: &dyn Measure) -> Metrics {
        let scale = scale(entity.text_size);
        let icon = entity.icon.clone().filter(|name| is_icon(name));
        let icon_width = if icon.is_some() { ICON + ICON_SPACE } else { 0. };
        let header = icon_width * scale + measure.width(&entity.name, Font::TextBold, NAME * scale);

        let (mut names, mut types, mut notes) = (0f32, 0f32, 0f32);
        for attribute in &entity.attributes {
            let detail = |text| measure.width(text, Font::Mono, DETAIL * scale);
            names = names.max(measure.width(&attribute.name, name_font(attribute), NAME * scale));
            types = types.max(attribute.kind.as_deref().map_or(0., detail));
            notes = notes.max(detail(&attribute.notes));
        }
        // A column without any text takes no space, not even the one before it.
        let more = [types, notes].into_iter().filter(|&width| width > 0.).map(|width| SPACE * scale + width);
        let columns = names + more.sum::<f32>();

        let height = HEADER + ROW * entity.attributes.len() as f32 + FOOT;
        Metrics {
            size: size(2. * SPACE * scale + header.max(columns), height * scale),
            scale,
            icon,
            types: 2. * SPACE * scale + names,
        }
    }

    /// From the entity's top to the middle of an attribute's row, or of the header.
    fn middle(&self, attribute: Option<usize>) -> f32 {
        self.scale * attribute.map_or(HEADER / 2., |row| HEADER + (row as f32 + 0.5) * ROW)
    }
}

/// Whether the bundled icons have one called `name`.
fn is_icon(name: &str) -> bool {
    // Debug builds look for the file on disk, where `../icons/user` or `User` could exist too.
    let plain = name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    plain && matches!(AllAssets.load(&format!("icons/{name}.svg")), Ok(Some(_)))
}

fn name_font(attribute: &erd::Attribute) -> Font {
    let mut notes = attribute.notes.split(|letter: char| !letter.is_alphanumeric());
    if notes.any(|note| note.eq_ignore_ascii_case("pk")) { Font::TextSemiBold } else { Font::Text }
}

/// The colours of one entity, and the width of its border.
struct Paint {
    fill: Hex,
    border: (Hex, f32),
    /// `None` if the header looks like the rest.
    header: Option<Hex>,
    /// For the name and the icon.
    name: Hex,
}

impl Paint {
    fn of(entity: &erd::Entity, palette: &Palette) -> Paint {
        let Some(colour) = entity.colour else {
            return Paint { fill: palette.panel, border: (palette.border, 1.), header: None, name: palette.text };
        };
        let colour = palette.resolve(colour);
        let fill = match entity.colour_mode {
            ColourMode::Pastel | ColourMode::Bold => palette.panel.mix(colour, 0.20),
            ColourMode::Outline => palette.panel,
        };
        let (border, header) = match entity.colour_mode {
            ColourMode::Pastel => ((palette.panel.mix(colour, 0.52), 1.), None),
            ColourMode::Bold => ((colour, 1.), Some(colour)),
            ColourMode::Outline => ((colour, 1.5), None),
        };
        let name = header.map_or_else(|| readable(colour, fill, palette), |header| palette.on(header));
        Paint { fill, border, header, name }
    }
}

/// The shade of `colour` for text on `surface`.
fn readable(colour: Hex, surface: Hex, palette: &Palette) -> Hex {
    let share = if palette.is_dark() { 0.25 } else { 0.52 };
    colour.readable(share, palette.text, surface)
}

/// A scene in the making.
struct Drawing<'a> {
    palette: &'a Palette,
    measure: &'a dyn Measure,
    shapes: Vec<Shape>,
    /// Around everything that was drawn so far.
    bounds: Option<Bounds<f32>>,
}

impl Drawing<'_> {
    fn finish(self, entities: Vec<Bounds<f32>>) -> Scene {
        let bounds = self.bounds.unwrap_or(Bounds { origin: Point::default(), size: EMPTY });
        Scene { bounds, shapes: self.shapes, entities }
    }

    /// Makes the drawing large enough for `bounds`.
    fn cover(&mut self, bounds: Bounds<f32>) {
        self.bounds = Some(self.bounds.map_or(bounds, |all| all.union(&bounds)));
    }

    /// Text inside of something that the drawing covers already, so there is no need to measure it.
    fn text(&mut self, at: Point<f32>, text: &str, font: Font, size: f32, colour: Hex) {
        self.shapes.push(Shape::Text { at, text: text.into(), font, size, colour });
    }

    /// Text that stands on its own.
    fn label(&mut self, at: Point<f32>, text: &str, font: Font, text_size: f32, colour: Hex) {
        // Both fonts reach one text size above the baseline, and three tenths of it below.
        let width = self.measure.width(text, font, text_size);
        self.cover(Bounds::new(point(at.x, at.y - text_size), size(width, 1.3 * text_size)));
        self.text(at, text, font, text_size, colour);
    }

    fn line(&mut self, points: Vec<Point<f32>>, radius: f32, colour: Hex) {
        for &point in &points {
            self.cover(Bounds::centered_at(point, size(LINE, LINE)));
        }
        self.shapes.push(Shape::Line { points, radius, colour, width: LINE });
    }

    /// The line of a relationship and what stands at its ends. `pair` is its one from `layout::pairs`.
    fn relationship(
        &mut self,
        relationship: &Relationship,
        pair: (usize, usize),
        notation: Notation,
        entities: &[Bounds<f32>],
        metrics: &[Metrics],
    ) {
        let (from, to) = match relationship.cardinality {
            Cardinality::OneToOne => ("1", "1"),
            Cardinality::OneToMany => ("1", "N"),
            Cardinality::ManyToOne => ("N", "1"),
            Cardinality::ManyToMany => ("N", "M"),
        };
        let mut ends = [(relationship.from, from), (relationship.to, to)];
        if relationship.from.entity != pair.0 {
            ends.reverse();
        }
        let [a, b] = ends.map(|(end, _)| entities[end.entity]);
        let middle = |end: End| entities[end.entity].top() + metrics[end.entity].middle(end.attribute);
        let [mut ay, mut by] = ends.map(|(end, _)| middle(end));
        if ends[0].0 == ends[1].0 {
            // Otherwise, the line would return on top of itself.
            (ay, by) = (ay - LOOP / 2., by + LOOP / 2.);
        }

        let path = route(a, ay, b, by);
        let colour = relationship.colour.map(|colour| self.palette.resolve(colour));
        let line = colour.unwrap_or_else(|| self.palette.muted.mix(self.palette.text, 0.20));
        let tips = [(path[0], path[1]), (path[path.len() - 1], path[path.len() - 2])];
        self.line(path, BEND.min((by - ay).abs() / 2.), line);

        for ((_, label), (tip, next)) in ends.into_iter().zip(tips) {
            // 1 if the line leaves the box to the right, and -1 if it leaves to the left.
            let side = (next.x - tip.x).signum();
            let at = |out: f32, down: f32| point(tip.x + side * out, tip.y + down);
            match notation {
                Notation::CrowsFoot if label == "1" => self.line(vec![at(BAR, -SPREAD), at(BAR, SPREAD)], 0., line),
                Notation::CrowsFoot => {
                    // The line itself is the prong in the middle.
                    self.line(vec![at(0., -SPREAD), at(PRONGS, 0.), at(0., SPREAD)], 0., line);
                }
                Notation::Chen => {
                    let mut start = at(LABEL, -LABEL_RISE);
                    if side < 0. {
                        start.x -= self.measure.width(label, Font::Mono, DETAIL);
                    }
                    let text = colour
                        .map_or(self.palette.text, |colour| readable(colour, self.palette.background, self.palette));
                    self.label(start, label, Font::Mono, DETAIL, text);
                }
            }
        }
    }

    fn entity(&mut self, entity: &erd::Entity, metrics: &Metrics, bounds: Bounds<f32>) {
        let paint = Paint::of(entity, self.palette);
        let scale = metrics.scale;
        let (left, right) = (bounds.left() + SPACE * scale, bounds.right() - SPACE * scale);
        let (name_size, detail_size) = (NAME * scale, DETAIL * scale);

        self.cover(bounds);
        let border = Some((paint.border.0, paint.border.1 * scale));
        self.shapes.push(Shape::Box { bounds, radius: RADIUS * scale, fill: Some(paint.fill), border, dashed: false });
        if let Some(fill) = paint.header {
            // Round at the top like the entity, and square at the bottom.
            let mut part = |top: f32, radius: f32| {
                let bounds = Bounds::new(
                    point(bounds.left(), bounds.top() + top * scale),
                    size(bounds.size.width, (HEADER - top) * scale),
                );
                self.shapes.push(Shape::Box {
                    bounds,
                    radius: radius * scale,
                    fill: Some(fill),
                    border: None,
                    dashed: false,
                });
            };
            part(0., RADIUS);
            part(HEADER / 2., 0.);
        }

        let middle = bounds.top() + metrics.middle(None) + NAME_DROP * scale;
        let mut name_left = left;
        if let Some(name) = &metrics.icon {
            let bounds = Bounds::new(point(left, middle - ICON * scale / 2.), size(ICON * scale, ICON * scale));
            self.shapes.push(Shape::Icon { bounds, name: name.clone(), colour: paint.name });
            name_left += (ICON + ICON_SPACE) * scale;
        }
        self.text(point(name_left, baseline(middle, name_size)), &entity.name, Font::TextBold, name_size, paint.name);

        let detail = self.palette.text.mix(self.palette.panel, 0.22);
        for (row, attribute) in entity.attributes.iter().enumerate() {
            let middle = bounds.top() + metrics.middle(Some(row));
            let at = point(left, baseline(middle, name_size));
            self.text(at, &attribute.name, name_font(attribute), name_size, self.palette.text);
            if let Some(kind) = &attribute.kind {
                let at = point(bounds.left() + metrics.types, baseline(middle, detail_size));
                self.text(at, kind, Font::Mono, detail_size, detail);
            }
            if !attribute.notes.is_empty() {
                let width = self.measure.width(&attribute.notes, Font::Mono, detail_size);
                let at = point(right - width, baseline(middle, detail_size));
                self.text(at, &attribute.notes, Font::Mono, detail_size, detail);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Point, Size, bounds, point, size};

    use super::{Font, Measure, Scene, Shape, build, notice, outline, sizes, towards};
    use crate::{
        colour::Hex,
        erd::{self, Erd},
        kei, layout,
        theme::{Palette, Theme},
    };

    /// Every letter is 7 units wide in names, and as much narrower or wider as other text is.
    struct Letters;

    impl Measure for Letters {
        fn width(&self, text: &str, _: Font, size: f32) -> f32 {
            text.chars().count() as f32 * size / 2.
        }
    }

    /// A light palette in which no two colours are the same.
    fn palette() -> Palette {
        Palette { accent: Hex(0x0a3069), ..Theme::default().light.unwrap() }
    }

    /// Every sample, and one diagram with everything that changes how a drawing looks.
    fn samples() -> Vec<Erd> {
        let example = kei::read(include_str!("../assets/samples/example.kei")).unwrap();
        let everything = "title A title that is wider than all of the entities below it, which are only a few\n\
            notation chen\n\
            users [icon: user, color: red, textSize: large] {\n  id uuid pk\n  manager_id uuid fk\n}\n\
            teams [icon: aws-ec2, color: #123456, colorMode: bold, textSize: medium] {\n  id uuid pk\n  name\n}\n\
            bills [color: blue, colorMode: outline]\n\
            users > users\nusers.manager_id > users.id\nusers <> teams: [color: green]\nbills - teams.name\n";
        let mut codes = example.diagrams.into_iter().map(|diagram| diagram.code).collect::<Vec<_>>();
        codes.push(include_str!("../assets/samples/game-planner.eraserdiagram").into());
        codes.push(everything.into());
        codes.push(everything.replace("notation chen\n", ""));
        let erds = codes.iter().map(|code| erd::parse(code)).collect::<Vec<_>>();
        assert!(erds.iter().all(|erd| erd.problems.is_empty() && !erd.entities.is_empty()));
        erds
    }

    fn positions(erd: &Erd) -> Vec<Point<f32>> {
        layout::arrange(&sizes(erd, &Letters), &layout::pairs(erd))
    }

    /// The first entity stands at the origin.
    fn draw_with(code: &str, palette: &Palette) -> Scene {
        let erd = erd::parse(code);
        assert_eq!(erd.problems, [], "{code}");
        let positions = positions(&erd);
        let positions = positions.iter().map(|&at| at - positions[0]).collect::<Vec<_>>();
        build(&erd, &positions, palette, &Letters)
    }

    fn draw(code: &str) -> Scene {
        draw_with(code, &palette())
    }

    /// Two entities of 40 × 40 with 200 units between them, `a` on the left.
    fn draw_pair(code: &str) -> Scene {
        let erd = erd::parse(&format!("a {{}}\nbb {{}}\n{code}"));
        assert_eq!(erd.problems, [], "{code}");
        let scene = build(&erd, &[point(0., 0.), point(233., 0.)], &palette(), &Letters);
        assert_eq!(scene.entities, [bounds(point(0., 0.), size(33., 40.)), bounds(point(233., 0.), size(40., 40.))]);
        scene
    }

    /// The position, font, size and colour of `text`, which has to be there exactly once.
    fn find(scene: &Scene, text: &str) -> (Point<f32>, Font, f32, Hex) {
        let mut found = scene.shapes.iter().filter_map(|shape| match shape {
            Shape::Text { at, text: other, font, size, colour } if other == text => Some((*at, *font, *size, *colour)),
            _ => None,
        });
        let first = found.next().unwrap_or_else(|| panic!("there is no {text:?}"));
        assert!(found.next().is_none(), "{text:?} is there more than once");
        first
    }

    fn lines(scene: &Scene) -> Vec<(Vec<(f32, f32)>, Hex)> {
        let line = |shape: &Shape| match shape {
            Shape::Line { points, colour, .. } => Some((points.iter().map(|p| (p.x, p.y)).collect(), *colour)),
            _ => None,
        };
        scene.shapes.iter().filter_map(line).collect()
    }

    /// The fill and the border of every box.
    fn boxes(scene: &Scene) -> Vec<(Hex, Option<(Hex, f32)>)> {
        let paint = |shape: &Shape| match shape {
            Shape::Box { fill: Some(fill), border, .. } => Some((*fill, *border)),
            _ => None,
        };
        scene.shapes.iter().filter_map(paint).collect()
    }

    fn extent(shape: &Shape) -> Bounds<f32> {
        match shape {
            Shape::Box { bounds, .. } | Shape::Icon { bounds, .. } => *bounds,
            Shape::Line { points, width, .. } => {
                let points = points.iter().map(|&point| Bounds::centered_at(point, size(*width, *width)));
                points.reduce(|all, next| all.union(&next)).unwrap()
            }
            Shape::Text { at, text, font, size: text_size, .. } => {
                let size = size(Letters.width(text, *font, *text_size), 1.3 * text_size);
                bounds(point(at.x, at.y - text_size), size)
            }
        }
    }

    fn assert_inside(inner: Bounds<f32>, outer: Bounds<f32>) {
        let (start, end) = (inner.origin - outer.origin, outer.bottom_right() - inner.bottom_right());
        let least = [start.x, start.y, end.x, end.y].into_iter().fold(f32::MAX, f32::min);
        assert!(least > -0.01, "{inner:?} is not inside {outer:?}");
    }

    #[test]
    fn entities_have_the_sizes_and_positions_they_were_given() {
        for erd in samples() {
            let (sizes, positions) = (sizes(&erd, &Letters), positions(&erd));
            let scene = build(&erd, &positions, &palette(), &Letters);
            assert_eq!(scene.entities.iter().map(|entity| entity.size).collect::<Vec<_>>(), sizes);
            assert_eq!(scene.entities.iter().map(|entity| entity.origin).collect::<Vec<_>>(), positions);
        }
    }

    #[test]
    fn everything_is_inside_the_bounds() {
        for erd in samples() {
            let scene = build(&erd, &positions(&erd), &palette(), &Letters);
            for shape in &scene.shapes {
                assert_inside(extent(shape), scene.bounds);
            }
            let used = scene.shapes.iter().map(extent).reduce(|all, next| all.union(&next)).unwrap();
            assert_inside(scene.bounds, used);
        }
    }

    #[test]
    fn everything_in_an_entity_is_inside_it() {
        for mut erd in samples() {
            (erd.relationships, erd.title) = (vec![], None);
            let scene = build(&erd, &positions(&erd), &palette(), &Letters);
            let mut current = None;
            for shape in &scene.shapes {
                // An entity starts with its own box.
                current = scene.entities.iter().copied().find(|entity| extent(shape) == *entity).or(current);
                assert_inside(extent(shape), current.unwrap());
            }
        }
    }

    #[test]
    fn paints_lines_then_entities_then_the_title() {
        let scene = draw("title Billing\nusers {}\nteams {}\nusers > teams\n");
        let order = scene.shapes.iter().map(|shape| match shape {
            Shape::Line { .. } => "line",
            Shape::Box { .. } => "box",
            Shape::Text { text, .. } => text,
            Shape::Icon { name, .. } => name,
        });
        let expected = ["line", "line", "line", "box", "users", "box", "teams", "Billing"];
        assert_eq!(order.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn columns_are_as_wide_as_their_widest_entry() {
        let scene = draw("users {\n  id uuid pk\n  team_id int fk\n}\n");
        // 13 at the sides and between the columns, which are 49, 25 and 12.5 wide.
        assert_eq!(scene.entities, [bounds(point(0., 0.), size(138.5, 32. + 2. * 21. + 8.))]);
        assert_eq!([find(&scene, "uuid").0.x, find(&scene, "int").0.x], [75., 75.]);
        assert_eq!([find(&scene, "pk").0.x, find(&scene, "fk").0.x], [113., 113.]);
        assert_eq!([find(&scene, "users").0.x, find(&scene, "id").0.x], [13., 13.]);

        let longer = draw("users {\n  id uuid pk\n  best_team_id int fk\n}\n");
        assert_eq!(longer.entities[0].size, scene.entities[0].size + size(35., 0.));
        assert_eq!([find(&longer, "uuid").0.x, find(&longer, "int").0.x], [110., 110.]);

        // Columns without any text take no space.
        assert_eq!(draw("users {\n  team_id\n}\n").entities[0].size.width, 13. + 49. + 13.);
        // A long name makes the entity wider, and notes stay on the right.
        let scene = draw("people_in_teams {\n  id uuid pk\n}\n");
        assert_eq!((scene.entities[0].size.width, find(&scene, "pk").0.x), (131., 131. - 13. - 12.5));
    }

    #[test]
    fn primary_keys_and_details_stand_out() {
        let palette = palette();
        let scene = draw("users {\n  id uuid \"fk, PK\"\n  apk text\n  build int apk\n}\n");
        for (text, font, size, colour) in [
            ("users", Font::TextBold, 14., palette.text),
            ("id", Font::TextSemiBold, 14., palette.text),
            ("build", Font::Text, 14., palette.text),
            ("uuid", Font::Mono, 12.5, palette.text.mix(palette.panel, 0.22)),
        ] {
            let found = find(&scene, text);
            assert_eq!((found.1, found.2, found.3), (font, size, colour), "{text}");
        }
    }

    #[test]
    fn colour_modes_differ_in_fill_border_and_header() {
        for palette in [palette(), Theme::default().dark.unwrap()] {
            let share = if palette.is_dark() { 0.25 } else { 0.52 };
            let tint = palette.panel.mix(palette.red, 0.20);
            let name = |surface| palette.red.readable(share, palette.text, surface);
            let header = (palette.red, None);
            for (mode, expected, name) in [
                ("pastel", vec![(tint, Some((palette.panel.mix(palette.red, 0.52), 1.)))], name(tint)),
                ("bold", vec![(tint, Some((palette.red, 1.))), header, header], palette.on(palette.red)),
                ("outline", vec![(palette.panel, Some((palette.red, 1.5)))], name(palette.panel)),
            ] {
                let code = format!("users [icon: user, color: red, colorMode: {mode}] {{\n  id uuid pk\n}}\n");
                let scene = draw_with(&code, &palette);
                assert_eq!(boxes(&scene), expected, "{mode}");
                assert_eq!(find(&scene, "users").3, name, "{mode}");
                assert!(
                    scene.shapes.iter().any(|shape| matches!(shape, Shape::Icon { colour, .. } if *colour == name))
                );

                let without = draw_with(&format!("users [colorMode: {mode}] {{}}\n"), &palette);
                assert_eq!(boxes(&without), [(palette.panel, Some((palette.border, 1.)))], "{mode}");
                assert_eq!(find(&without, "users").3, palette.text, "{mode}");
            }
        }
    }

    #[test]
    fn a_bold_header_is_round_only_at_the_top() {
        let scene = draw("users [color: red, colorMode: bold] {\n  id\n}\n");
        let parts = scene.shapes.iter().filter_map(|shape| match shape {
            Shape::Box { bounds, radius, border: None, .. } => Some((*bounds, *radius)),
            _ => None,
        });
        let width = scene.entities[0].size.width;
        let expected = [(bounds(point(0., 0.), size(width, 32.)), 9.), (bounds(point(0., 16.), size(width, 16.)), 0.)];
        assert_eq!(parts.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn only_named_colours_follow_the_theme() {
        let (light, dark) = (palette(), Theme::default().dark.unwrap());
        let header = |colour: &str, palette: &Palette| {
            boxes(&draw_with(&format!("users [color: {colour}, colorMode: bold] {{}}\n"), palette))[1].0
        };
        assert_eq!([header("#123456", &light), header("#123456", &dark)], [Hex(0x123456); 2]);
        assert_eq!([header("red", &light), header("red", &dark)], [light.red, dark.red]);
        assert_ne!(light.red, dark.red);
    }

    #[test]
    fn draws_only_icons_that_exist() {
        let icons = |scene: &Scene| {
            let icon = |shape: &Shape| match shape {
                Shape::Icon { bounds, name, .. } => Some((*bounds, name.clone())),
                _ => None,
            };
            scene.shapes.iter().filter_map(icon).collect::<Vec<_>>()
        };
        let plain = draw("users {}\n");
        let user = draw("users [icon: user] {}\n");
        assert_eq!(icons(&user), [(bounds(point(13., 9.5), size(15., 15.)), "user".to_string())]);
        assert_eq!(user.entities[0].size, plain.entities[0].size + size(21., 0.));
        assert_eq!(find(&user, "users").0, find(&plain, "users").0 + point(21., 0.));
        for unknown in ["aws-ec2", "../icons/user", "User", "user.svg"] {
            assert_eq!(draw(&format!("users [icon: {unknown}] {{}}\n")), plain, "{unknown}");
        }
    }

    #[test]
    fn crows_feet_show_the_cardinality() {
        let palette = palette();
        let line = palette.muted.mix(palette.text, 0.20);
        let run = vec![(33., 16.), (233., 16.)];
        let prongs = [vec![(33., 10.5), (44., 16.), (33., 21.5)], vec![(233., 10.5), (222., 16.), (233., 21.5)]];
        let bars = [vec![(40., 10.5), (40., 21.5)], vec![(226., 10.5), (226., 21.5)]];
        for (code, a, b) in [
            ("a < bb", &bars[0], &prongs[1]),
            ("bb > a", &bars[0], &prongs[1]),
            ("a > bb", &prongs[0], &bars[1]),
            ("a - bb", &bars[0], &bars[1]),
            ("a <> bb", &prongs[0], &prongs[1]),
        ] {
            let mut found = lines(&draw_pair(code)).into_iter().map(|(points, colour)| {
                assert_eq!(colour, line);
                points
            });
            let mut path = found.next().unwrap();
            path.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(path, run, "{code}");
            let mut ends = found.collect::<Vec<_>>();
            ends.sort_by(|a, b| a[0].0.total_cmp(&b[0].0));
            assert_eq!(ends, [a.clone(), b.clone()], "{code}");
        }
    }

    #[test]
    fn chen_labels_show_the_cardinality() {
        // 8 outside the box and 6 above the line. Every letter is 6.25 wide.
        let (left, right) = (point(41., 10.), point(233. - 8. - 6.25, 10.));
        for (code, labels) in [("a > bb", ["N", "1"]), ("a < bb", ["1", "N"]), ("a <> bb", ["N", "M"])] {
            let scene = draw_pair(&format!("notation chen\n{code}"));
            assert_eq!(lines(&scene).len(), 1, "{code}");
            for (label, at) in labels.into_iter().zip([left, right]) {
                assert_eq!(find(&scene, label), (at, Font::Mono, 12.5, palette().text), "{code}");
            }
        }
        let both = draw_pair("notation chen\na - bb");
        let ones = both.shapes.iter().filter(|shape| matches!(shape, Shape::Text { text, .. } if text == "1"));
        assert_eq!(ones.count(), 2);
    }

    #[test]
    fn lines_have_the_colour_of_their_relationship() {
        let palette = palette();
        assert!(lines(&draw_pair("a > bb: [color: orange]")).iter().all(|(_, colour)| *colour == palette.orange));
        let scene = draw_pair("notation chen\na > bb: [color: yellow]");
        assert_eq!(lines(&scene)[0].1, palette.yellow);
        assert!(find(&scene, "N").3.contrast(palette.background) >= 4.5);
    }

    #[test]
    fn lines_start_at_the_row_of_their_attribute() {
        let erd = erd::parse("users [textSize: large] {\n  id\n  email\n}\nteams {\n  id\n}\nteams.id > users.email\n");
        let scene = build(&erd, &[point(0., 100.), point(400., 0.)], &palette(), &Letters);
        let (path, _) = &lines(&scene)[0];
        assert_eq!((path[0].1, path[3].1), (100. + 1.5 * (32. + 1.5 * 21.), 32. + 0.5 * 21.));
        let radius = |scene: &Scene| match &scene.shapes[0] {
            Shape::Line { radius, .. } => *radius,
            other => panic!("{other:?} is not a line"),
        };
        assert_eq!(radius(&scene), 9.);
        // Where the line hardly rises, there is only room for smaller corners.
        let scene = build(&erd, &[point(0., 100.), point(400., 142.75)], &palette(), &Letters);
        assert_eq!(radius(&scene), 5.);
    }

    #[test]
    fn a_relationship_with_itself_is_a_loop_on_the_right() {
        for (code, heights) in [("users > users", (8., 24.)), ("users.id > users.id", (34.5, 50.5))] {
            let scene = draw(&format!("users {{\n  id\n}}\n{code}\n"));
            let right = scene.entities[0].right();
            let lines = lines(&scene);
            let (path, _) = &lines[0];
            assert_eq!((path[0], path[3]), ((right, heights.0), (right, heights.1)), "{code}");
            assert!(path[1].0 > right && path[2].0 > right, "{code}");
            // Prongs where it starts, a bar where it ends.
            assert_eq!((lines[1].0.len(), lines[2].0.len()), (3, 2), "{code}");
            assert_eq!((lines[1].0[1].1, lines[2].0[0].1), (heights.0, heights.1 - 5.5), "{code}");
        }
    }

    #[test]
    fn the_text_size_multiplies_all_measures_of_an_entity() {
        let code = |size: &str| format!("users [icon: user, textSize: {size}] {{\n  id uuid pk\n  team_id\n}}\n");
        let small = draw(&code("small"));
        for (name, factor) in [("medium", 1.25), ("large", 1.5)] {
            let scaled = draw(&code(name));
            assert_eq!(scaled.shapes.len(), small.shapes.len());
            for (shape, small) in scaled.shapes.iter().zip(&small.shapes) {
                assert_inside(extent(shape), extent(small) * factor);
                assert_inside(extent(small) * factor, extent(shape));
                match (shape, small) {
                    (Shape::Text { size, .. }, Shape::Text { size: small, .. }) => assert_eq!(*size, small * factor),
                    (
                        Shape::Box { radius, border: Some((_, width)), .. },
                        Shape::Box { radius: small_radius, border: Some((_, small_width)), .. },
                    ) => assert_eq!((*radius, *width), (small_radius * factor, small_width * factor)),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn the_title_stands_above_the_topmost_entity() {
        let erd = erd::parse("title Billing\nusers {}\nteams {}\n");
        let scene = build(&erd, &[point(50., 90.), point(200., 30.)], &palette(), &Letters);
        assert_eq!(find(&scene, "Billing"), (point(50., 14.), Font::TextBold, 18., palette().text));
        assert_eq!(scene.bounds.top(), -4.);
    }

    #[test]
    fn nothing_to_draw_still_has_a_size() {
        let scene = draw("entity-relationship-diagram\n");
        assert_eq!((scene.shapes.len(), scene.entities.len()), (0, 0));
        assert_eq!(scene.bounds, bounds(point(0., 0.), size(120., 60.)));
        // A title is there from the start.
        let scene = draw("title Billing\n");
        assert_eq!((scene.shapes.len(), scene.bounds.size), (1, Size { width: 63., height: 1.3 * 18. }));
    }

    #[test]
    fn a_notice_is_a_dashed_box_around_its_text() {
        let palette = palette();
        let text = "Flow charts are not supported yet";
        let scene = notice(text, &palette, &Letters);
        assert_eq!((scene.shapes.len(), scene.entities.len()), (2, 0));
        assert_eq!(boxes(&scene), [(palette.panel, Some((palette.border, 1.)))]);
        assert!(matches!(scene.shapes[0], Shape::Box { bounds, dashed: true, .. } if bounds == scene.bounds));
        let (at, font, size, colour) = find(&scene, text);
        assert_eq!((font, size, colour), (Font::Text, 14., palette.muted));
        assert_eq!(at.x + Letters.width(text, font, size) / 2., scene.bounds.center().x);
        assert_inside(extent(&scene.shapes[1]), scene.bounds);
    }

    #[test]
    fn the_outline_grows_with_the_entity() {
        let erd = erd::parse("small {}\nlarge [textSize: large] {}\n");
        let at = bounds(point(10., 20.), size(100., 60.));
        for (entity, scale) in erd.entities.iter().zip([1., 1.5]) {
            let expected = Shape::Box {
                // 2 wide and 2 away from the entity.
                bounds: at.dilate(4. * scale),
                radius: 13. * scale,
                fill: None,
                border: Some((palette().accent, 2. * scale)),
                dashed: false,
            };
            assert_eq!(outline(entity, at, &palette()), expected);
        }
    }
    #[test]
    fn corners_start_at_their_radius() {
        assert_eq!(towards(point(10., 10.), point(10., -90.), 9.), point(10., 1.));
        assert_eq!(towards(point(0., 0.), point(30., 40.), 5.), point(3., 4.));
    }
}
