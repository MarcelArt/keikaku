//! Pictures of diagrams: turns scenes into SVG, and SVG into letters without fonts and into pixels.

use std::fmt::Write as _;

use gpui_kit::{AssetSource as _, Point, assets::AllAssets};
use resvg::{
    tiny_skia,
    usvg::{self, roxmltree},
};

use crate::{
    colour::Hex,
    scene::{Scene, Shape, towards},
};

/// Around the drawing, in canvas units.
const MARGIN: f32 = 24.;
/// How many pixels one canvas unit gets.
const SCALE: f32 = 2.;
/// The longest side of a picture in pixels.
const LONGEST: f32 = 16_384.;

pub struct Picture<'a> {
    /// Each scene with its diagram's placement.
    pub scenes: Vec<(Point<f32>, &'a Scene)>,
    /// `None` for a transparent background.
    pub background: Option<Hex>,
}

/// The picture as SVG, with text that still needs its fonts. One canvas unit is one unit there.
pub fn svg(picture: &Picture) -> String {
    let areas = picture.scenes.iter().map(|(placement, scene)| scene.bounds + *placement);
    let area = areas.reduce(|all, next| all.union(&next)).unwrap_or_default().dilate(MARGIN);
    let (x, y, width, height) = (area.origin.x, area.origin.y, area.size.width, area.size.height);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {width} {height}">"#
    );
    if let Some(background) = picture.background {
        svg += &format!(r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" fill="{background}"/>"#);
    }
    for (placement, scene) in &picture.scenes {
        svg += &format!(r#"<g transform="translate({} {})">"#, placement.x, placement.y);
        svg.extend(scene.shapes.iter().map(element));
        svg += "</g>";
    }
    svg + "</svg>"
}

/// Reads `svg`. Its letters come from `fonts`, and from the system's fonts if they lack one.
pub fn tree(svg: &str, fonts: &[&'static [u8]]) -> Result<usvg::Tree, usvg::Error> {
    let mut options = usvg::Options::default();
    let known = options.fontdb_mut();
    known.load_system_fonts();
    for font in fonts {
        known.load_font_data(font.to_vec());
    }
    usvg::Tree::from_str(svg, &options)
}

/// The picture as SVG that looks the same without its fonts, because all text is outlines.
pub fn outlined_svg(tree: &usvg::Tree) -> String {
    tree.to_string(&usvg::WriteOptions { preserve_text: false, ..Default::default() })
}

/// How many pixels one unit gets in `pixels`. That is twice the size, or less if a side would be
/// longer than 16,384 pixels.
fn scale(tree: &usvg::Tree) -> f32 {
    SCALE.min(LONGEST / tree.size().width().max(tree.size().height()))
}

/// Whether the picture is too large for `pixels` to give it its usual size.
pub fn is_reduced(tree: &usvg::Tree) -> bool {
    scale(tree) < SCALE
}

/// `None` if there is no way to hold a picture of this size.
pub fn pixels(tree: &usvg::Tree) -> Option<tiny_skia::Pixmap> {
    let scale = scale(tree);
    let [width, height] = [tree.size().width(), tree.size().height()].map(|side| (side * scale).ceil() as u32);
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
    Some(pixels)
}

fn element(shape: &Shape) -> String {
    match shape {
        Shape::Box { bounds, radius, fill, border, dashed } => {
            let fill = fill.map_or("none".into(), |fill| fill.to_string());
            let (width, border) = border.map_or((0., String::new()), |(colour, width)| {
                // As long as the canvas draws them.
                let dashes = if *dashed { format!(r#" stroke-dasharray="{} {width}""#, 2. * width) } else { "".into() };
                (width, format!(r#" stroke="{colour}" stroke-width="{width}"{dashes}"#))
            });
            // SVG draws the border on both sides of the rectangle, but all of it belongs inside `bounds`.
            let (inside, radius) = (bounds.dilate(-width / 2.), (radius - width / 2.).max(0.));
            format!(
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{radius}" fill="{fill}"{border}/>"#,
                inside.origin.x, inside.origin.y, inside.size.width, inside.size.height
            )
        }
        Shape::Line { points, radius, colour, width } => {
            format!(r#"<path d="{}" fill="none" stroke="{colour}" stroke-width="{width}"/>"#, path(points, *radius))
        }
        Shape::Text { at, text, font, size, colour } => format!(
            r#"<text x="{}" y="{}" font-family="{}" font-weight="{}" font-size="{size}" fill="{colour}" xml:space="preserve">{}</text>"#,
            at.x,
            at.y,
            font.family(),
            font.weight(),
            escaped(text)
        ),
        Shape::Icon { bounds, name, colour } => {
            let (at, scale) = (bounds.origin, bounds.size.width / 24.);
            let content = icon(name, *colour).unwrap_or_default();
            format!(r#"<g transform="translate({} {}) scale({scale})" fill="{colour}">{content}</g>"#, at.x, at.y)
        }
    }
}

/// The way of a line through `points`, with the same corners as on the canvas.
fn path(points: &[Point<f32>], radius: f32) -> String {
    let mut path = String::new();
    let mut add =
        |command: &str, at: Point<f32>| write!(path, "{command}{} {}", at.x, at.y).expect("a string has room");
    for (index, &at) in points.iter().enumerate() {
        match (index.checked_sub(1).map(|before| points[before]), points.get(index + 1)) {
            (None, _) => add("M", at),
            (Some(before), Some(&after)) if radius > 0. => {
                add("L", towards(at, before, radius));
                add("Q", at);
                add(" ", towards(at, after, radius));
            }
            _ => add("L", at),
        }
    }
    path
}

/// The content of an icon's file, all of it in `colour`. The canvas uses the file as a stencil, so the
/// few icons that bring a colour of their own do not keep it there either.
fn icon(name: &str, colour: Hex) -> Option<String> {
    let file = AllAssets.load(&format!("icons/{name}.svg")).ok()??;
    let text = std::str::from_utf8(&file).ok()?;
    let file = roxmltree::Document::parse(text).ok()?;
    let icon = file.root_element();
    let mut group = String::from("<g");
    for attribute in icon.attributes() {
        if attribute.name() == "fill" || attribute.name().starts_with("stroke") {
            group += &format!(r#" {}="{}""#, attribute.name(), attribute.value());
        }
    }
    group += ">";
    group.extend(icon.children().map(|child| &text[child.range()]));
    let mut group = group + "</g>";
    for own in ["currentColor", "#000000", "black"] {
        group = group.replace(&format!("\"{own}\""), &format!("\"{colour}\""));
    }
    Some(group)
}

/// `text` as XML has to write it. It has no way to write some control characters, which are left out.
fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped += "&amp;",
            '<' => escaped += "&lt;",
            '>' => escaped += "&gt;",
            '"' => escaped += "&quot;",
            '\t' | '\n' | '\r' => escaped.push(letter),
            '\0'..' ' | '\u{fffe}' | '\u{ffff}' => {}
            _ => escaped.push(letter),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AssetSource as _, Bounds, Point, assets::AllAssets, bounds, point, size};
    use resvg::usvg;

    use super::{MARGIN, Picture, is_reduced, outlined_svg, path, pixels, svg, tree};
    use crate::{
        colour::Hex,
        erd, kei, layout,
        scene::{self, Font, Measure, Scene, Shape},
        theme::{Palette, Theme},
        ui::FONTS,
    };

    /// Every letter is half as wide as the text is high.
    struct Letters;

    impl Measure for Letters {
        fn width(&self, text: &str, _: Font, size: f32) -> f32 {
            text.chars().count() as f32 * size / 2.
        }
    }

    fn palette() -> Palette {
        Theme::default().light.unwrap()
    }

    fn draw(code: &str) -> Scene {
        let erd = erd::parse(code);
        assert_eq!(erd.problems, [], "{code}");
        let positions = layout::arrange(&scene::sizes(&erd, &Letters), &layout::pairs(&erd));
        scene::build(&erd, &positions, &palette(), &Letters)
    }

    /// The first diagram of the example.
    fn sample() -> Scene {
        draw(&kei::read(include_str!("../assets/samples/example.kei")).unwrap().diagrams[0].code)
    }

    /// A scene that covers `area`, whatever `shapes` do.
    fn scene(area: Bounds<f32>, shapes: Vec<Shape>) -> Scene {
        Scene { bounds: area, shapes, entities: vec![] }
    }

    /// A scene without shapes whose picture is this large, with its margins.
    fn blank(width: f32, height: f32) -> Scene {
        scene(bounds(point(-7., 30.), size(width - 2. * MARGIN, height - 2. * MARGIN)), vec![])
    }

    fn written(scene: &Scene) -> String {
        svg(&Picture { scenes: vec![(Point::default(), scene)], background: None })
    }

    /// Reads what `svg` wrote, which fails if it is not valid.
    fn read(svg: &str) -> usvg::Tree {
        tree(svg, &FONTS).unwrap_or_else(|error| panic!("{error}: {svg}"))
    }

    /// Everything in `group`, and in the groups inside it.
    fn all(group: &usvg::Group) -> Vec<&usvg::Node> {
        let nodes = group.children().iter().flat_map(|node| match node {
            usvg::Node::Group(group) => all(group),
            node => vec![node],
        });
        nodes.collect()
    }

    /// The text of a picture, one entry for each `Shape::Text`.
    fn texts(tree: &usvg::Tree) -> Vec<String> {
        let texts = all(tree.root()).into_iter().filter_map(|node| match node {
            usvg::Node::Text(text) => Some(text.chunks().iter().map(|chunk| chunk.text()).collect()),
            _ => None,
        });
        texts.collect()
    }

    /// Red, green, blue and opacity in a corner of the picture.
    fn corner(svg: &str) -> [u8; 4] {
        let pixel = pixels(&read(svg)).unwrap().pixels()[0].demultiply();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    }

    #[test]
    fn has_the_size_of_the_drawing_and_its_margins() {
        let scene = sample();
        let tree = read(&written(&scene));
        let drawing = scene.bounds.size;
        assert_eq!((tree.size().width(), tree.size().height()), (drawing.width + 48., drawing.height + 48.));
        let expected = scene.shapes.iter().filter_map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        assert_eq!(texts(&tree), expected.collect::<Vec<_>>());
    }

    #[test]
    fn keeps_text_as_it_is() {
        let shown = |text: &str| {
            let at = point(0., 0.);
            let text = Shape::Text { at, text: text.into(), font: Font::Text, size: 14., colour: Hex(0) };
            let svg = written(&scene(bounds(at, size(100., 100.)), vec![text]));
            (texts(&read(&svg)).concat(), svg)
        };
        let (text, svg) = shown(r#"a<b & "c""#);
        assert_eq!(text, r#"a<b & "c""#);
        assert!(svg.contains("a&lt;b &amp; &quot;c&quot;"), "{svg}");
        for text in ["  order   items ", "größe 表", "]]>", "&amp;"] {
            assert_eq!(shown(text).0, text);
        }
        // XML has no way to write these.
        assert_eq!(shown("a\0b\u{1b}c\u{ffff}d").0, "abcd");
    }

    #[test]
    fn needs_no_fonts_once_its_text_is_outlined() {
        let tree = read(&written(&sample()));
        let outlined = outlined_svg(&tree);
        assert!(outlined.contains("<path") && !outlined.contains("<text"), "{outlined}");
        // This one knows no fonts at all.
        let alone = usvg::Tree::from_str(&outlined, &usvg::Options::default()).unwrap();
        let [with, without] = [&tree, &alone].map(|tree| pixels(tree).unwrap());
        assert_eq!((with.width(), with.height()), (without.width(), without.height()));
        // The outlines are rounded a little, which may show at the edge of a letter.
        let different = with.data().iter().zip(without.data()).filter(|(a, b)| a.abs_diff(**b) > 8).count();
        assert!(different < with.data().len() / 10_000, "{different}");
    }

    #[test]
    fn has_twice_the_size_in_pixels_unless_that_is_too_large() {
        for (width, height, expected, reduced) in
            [(300., 80., (600, 160), false), (8192., 60., (16_384, 120), false), (20_000., 100., (16_384, 82), true)]
        {
            let tree = read(&written(&blank(width, height)));
            let pixels = pixels(&tree).unwrap();
            assert_eq!(((pixels.width(), pixels.height()), is_reduced(&tree)), (expected, reduced), "{width}");
        }
    }

    #[test]
    fn the_background_is_the_canvas_or_nothing() {
        let (scene, palette) = (blank(100., 100.), palette());
        let with = |background| corner(&svg(&Picture { scenes: vec![(point(900., -50.), &scene)], background }));
        let [_, red, green, blue] = palette.background.0.to_be_bytes();
        assert_eq!(with(Some(palette.background)), [red, green, blue, 255]);
        assert_eq!(with(None), [0; 4]);
    }

    #[test]
    fn diagrams_keep_their_places() {
        let area = bounds(point(-10., 5.), size(100., 40.));
        let shape = Shape::Box { bounds: area, radius: 9., fill: Some(Hex(0xff0000)), border: None, dashed: false };
        let scene = scene(area, vec![shape]);
        let scenes = vec![(point(0., 0.), &scene), (point(900., 0.), &scene)];
        let tree = read(&svg(&Picture { scenes, background: None }));
        assert_eq!((tree.size().width(), tree.size().height()), (900. + 100. + 48., 40. + 48.));
        let places = all(tree.root()).into_iter().map(|node| {
            let place = node.abs_bounding_box();
            (place.x(), place.y(), place.width(), place.height())
        });
        assert_eq!(places.collect::<Vec<_>>(), [(24., 24., 100., 40.), (924., 24., 100., 40.)]);
    }

    #[test]
    fn borders_lie_inside_their_box() {
        let area = bounds(point(0., 0.), size(100., 40.));
        for dashed in [false, true] {
            let border = Some((Hex(0x00ff00), 4.));
            let shape = Shape::Box { bounds: area, radius: 9., fill: None, border, dashed };
            let tree = read(&written(&scene(area, vec![shape])));
            let [usvg::Node::Path(path)] = all(tree.root())[..] else { panic!("there is more than one shape") };
            let (place, line) = (path.abs_stroke_bounding_box(), path.stroke().unwrap());
            assert_eq!((place.x(), place.y(), place.width(), place.height()), (24., 24., 100., 40.));
            assert_eq!(line.dasharray(), dashed.then_some(&[8., 4.][..]));
            assert!(path.fill().is_none());
        }
    }

    #[test]
    fn lines_turn_like_on_the_canvas() {
        let points = [point(0., 0.), point(30., 0.), point(30., 40.)];
        assert_eq!(path(&points, 9.), "M0 0L21 0Q30 0 30 9L30 40");
        assert_eq!(path(&points, 0.), "M0 0L30 0L30 40");
        assert_eq!(path(&points[..2], 9.), "M0 0L30 0");
    }

    #[test]
    fn every_icon_has_the_colour_of_its_name() {
        let colour = Hex(0x1e66f5);
        let names = AllAssets.list("icons/").unwrap();
        let icons = names.iter().map(|path| {
            let name = path.trim_start_matches("icons/").trim_end_matches(".svg");
            Shape::Icon { bounds: bounds(point(8., 8.), size(15., 15.)), name: name.into(), colour }
        });
        let icons = icons.collect::<Vec<_>>();
        assert!(icons.len() > 1000);
        let tree = read(&written(&scene(bounds(point(0., 0.), size(31., 31.)), icons.clone())));
        let shapes = all(tree.root());
        assert!(shapes.len() >= icons.len());
        let mut strays = 0;
        for node in shapes {
            let usvg::Node::Path(path) = node else { panic!("{node:?} is not a path") };
            for paint in
                [path.fill().map(|fill| fill.paint()), path.stroke().map(|line| line.paint())].into_iter().flatten()
            {
                assert_eq!(*paint, usvg::Paint::Color(usvg::Color::new_rgb(0x1e, 0x66, 0xf5)), "{path:?}");
            }
            let place = path.abs_stroke_bounding_box();
            // One of them, `save-off`, has a stray line beside it, which the canvas cuts off.
            if place.left() > 48. {
                strays += 1;
            } else {
                assert!(place.left() >= 31. && place.right() <= 48., "{place:?}");
            }
        }
        assert_eq!(strays, 1);
    }
}
