//! Every drawing can be found and drawn.

use tidy_icons::{Outline, all, named, outlines, titled, triangles};

#[test]
fn names_and_titles_are_there_once() {
    let mut names = std::collections::HashSet::new();
    for d in all() {
        assert!(names.insert(d.name), "{} twice", d.name);
        assert_eq!(titled(d.title), Some(d), "{} twice", d.title);
        assert_eq!(named(d.name), Some(d));
    }
    assert_eq!(named("something"), None);
}

#[test]
fn all_lines_are_understood_and_inside() {
    for d in all() {
        assert!(!d.lines.is_empty() || d.filled().next().is_some(), "{} is empty", d.name);
        for path in d.filled().map(|f| f.0).chain([d.lines]) {
            let found = outlines(path);
            let begins = path.matches(['M', 'm']).count();
            assert!(found.len() >= begins, "{}: {path}", d.name);
            let ends = path.matches(['Z', 'z']).count();
            assert_eq!(found.iter().filter(|o| o.closed).count(), ends, "{}: {path}", d.name);
            let mut points = found.iter().flat_map(|o| &o.points).flatten();
            assert!(points.all(|v| (0.0..=24.0).contains(v)), "{}: {found:?}", d.name);
        }
        for (path, _) in d.filled() {
            for o in outlines(path) {
                assert_eq!(triangles(&o.points).len(), o.points.len() - 2, "{}: {path}", d.name);
            }
        }
        assert!(d.svg().contains(d.lines));
    }
}

#[test]
fn paths_are_read() {
    let square = Outline { points: vec![[1.0, 1.0], [3.0, 1.0], [3.0, 3.5], [1.0, 3.5]], closed: true };
    assert_eq!(outlines("M1 1H3V3.5H1Z"), std::slice::from_ref(&square));
    assert_eq!(outlines("M1 1h2v2.5h-2v-2.5z"), [square]);
    // Numbers without anything between them, and more points without a letter.
    let line = Outline { points: vec![[1.5, 0.5], [2.0, 0.0], [2.5, 1.0]], closed: false };
    assert_eq!(outlines("M1.5.5l.5-.5.5 1"), [line]);
    // Half a circle to the right of its ends.
    let half = &outlines("M5 0a5 5 0 0 1 0 10")[0].points;
    assert!(half.iter().all(|p| (((p[0] - 5.0).powi(2) + (p[1] - 5.0).powi(2)).sqrt() - 5.0).abs() < 1e-3));
    assert!(half.iter().any(|p| p[0] > 9.9));
}

#[test]
fn a_shape_with_a_dent_is_filled() {
    let points = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.0, 1.0], [0.0, 4.0]];
    let area: f32 = triangles(&points)
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
        })
        .sum();
    assert!((area - 10.0).abs() < 1e-3, "{area}");
}
