use super::*;
use vz_core::svg_geometry::{TextMetrics, read};

/// Every character as wide as half its size: a 13 px text is 6.5 px a character, its box 10.4 px above the
/// baseline and 2.6 px below
struct Half;

impl TextMetrics for Half {
    fn advance(&self, text: &str, font_px: f64, _: bool, _: bool) -> f64 {
        text.chars().count() as f64 * font_px / 2.0
    }
}

/// The findings of a figure of `body` on a 400 by 200 canvas, one line each: rule, names and detail
fn found(body: &str) -> Vec<String> {
    let svg = format!("<svg viewBox=\"0 0 400 200\">\n{body}\n</svg>");
    let geometry = read(&svg, &Half).expect("the figure reads");
    check(&geometry)
        .expect("few items")
        .iter()
        .map(|f| format!("{}: {}", f.key(), f.detail))
        .collect()
}

#[test]
fn stacked_texts_may_touch_but_texts_side_by_side_keep_a_px() {
    let stacked = "<text x=\"20\" y=\"40\">upper</text>\n<text x=\"20\" y=\"53\">lower</text>";
    assert_eq!(found(stacked), Vec::<String>::new());
    let side = "<text x=\"20\" y=\"40\">left</text>\n<text x=\"46.5\" y=\"40\">right</text>";
    assert_eq!(
        found(side),
        ["text-overlap 'left' / 'right': 0.5 px apart, 1 px at least"]
    );
}

#[test]
fn a_line_that_strokes_nothing_crosses_no_text() {
    let faint = "<text x=\"20\" y=\"40\">label</text>\n<path d=\"M10 36 H100\" class=\"faint\"/>";
    assert_eq!(found(faint), Vec::<String>::new());
    let drawn = "<text x=\"20\" y=\"40\">label</text>\n<path d=\"M10 36 H100\" class=\"line\"/>";
    assert_eq!(
        found(drawn),
        ["text-crossing 'label' / path at 10,36: the line runs through the text"]
    );
}

#[test]
fn a_segment_edge_under_a_label_in_its_frame_crosses_nothing() {
    let segments = concat!(
        "<rect x=\"10\" y=\"10\" width=\"14\" height=\"30\" class=\"tint-teal\"/>\n",
        "<rect x=\"24\" y=\"10\" width=\"60\" height=\"30\" class=\"tint-blue\"/>\n",
        "<rect x=\"10\" y=\"10\" width=\"74\" height=\"30\" class=\"thin\"/>\n",
        "<text x=\"20\" y=\"30\">ab</text>",
    );
    assert_eq!(found(segments), Vec::<String>::new());
    let unframed = concat!(
        "<rect x=\"10\" y=\"10\" width=\"14\" height=\"30\" class=\"tint-teal\"/>\n",
        "<text x=\"20\" y=\"30\">ab</text>",
    );
    assert_eq!(
        found(unframed),
        ["text-crossing rect at 10,10 / 'ab': the shape's edge runs through the text"]
    );
}

#[test]
fn a_curve_is_measured_by_its_outline_not_its_control_points() {
    assert_eq!(
        found("<path d=\"M100 80 Q150 -20 200 80\" class=\"line\"/>"),
        Vec::<String>::new()
    );
    assert_eq!(
        found("<path d=\"M100 80 Q150 -100 200 80\" class=\"line\"/>"),
        ["off-canvas path at 100,-100: 10 px past the top edge of the viewBox"]
    );
}

#[test]
fn a_name_an_earlier_item_has_gets_its_count() {
    let twice = concat!(
        "<text x=\"20\" y=\"40\">run</text>\n<text x=\"30\" y=\"40\">run</text>\n",
        "<text x=\"390\" y=\"190\">run</text>",
    );
    assert_eq!(
        found(twice),
        [
            "text-overlap 'run' / 'run' (2): over each other by 9.5 px by 13 px",
            "off-canvas 'run' (3): 9.5 px past the right edge of the viewBox"
        ]
    );
}

#[test]
fn a_text_needs_three_px_from_a_side_of_its_box_but_one_from_its_top() {
    let box_at = |x: f64, y: f64| {
        format!(
            "<rect x=\"10\" y=\"10\" width=\"60\" height=\"30\" class=\"thin\"/>\n<text x=\"{x}\" y=\"{y}\">ab</text>"
        )
    };
    assert_eq!(found(&box_at(13.0, 21.4)), Vec::<String>::new());
    assert_eq!(
        found(&box_at(12.0, 30.0)),
        ["crowded rect at 10,10 / 'ab': 2 px from the box's left edge, 3 px at least"]
    );
    assert_eq!(
        found(&box_at(30.0, 20.9)),
        ["crowded rect at 10,10 / 'ab': 0.5 px from the box's top edge, 1 px at least"]
    );
}

#[test]
fn boxes_in_a_row_a_few_px_apart_miss_and_exact_or_unseen_ones_do_not() {
    let row = |dy: f64| {
        format!(
            concat!(
                "<rect x=\"20\" y=\"20\" width=\"80\" height=\"40\" class=\"thin\"/>\n",
                "<text x=\"60\" y=\"45\" text-anchor=\"middle\">a</text>\n",
                "<rect x=\"140\" y=\"{y}\" width=\"80\" height=\"40\" class=\"thin\"/>\n",
                "<text x=\"180\" y=\"{t}\" text-anchor=\"middle\">b</text>",
            ),
            y = 20.0 + dy,
            t = 45.0 + dy,
        )
    };
    assert_eq!(found(&row(0.0)), Vec::<String>::new());
    assert_eq!(found(&row(0.5)), Vec::<String>::new());
    assert_eq!(
        found(&row(2.0)),
        ["near-miss rect at 20,20 / rect at 140,22: 2 px off one row (y 20 and 22)"]
    );
    assert_eq!(found(&row(6.0)), Vec::<String>::new());
}

#[test]
fn texts_of_another_anchor_or_size_are_not_compared() {
    let pair = |second: &str| format!("<text x=\"20\" y=\"40\">left</text>\n{second}");
    assert_eq!(
        found(&pair("<text x=\"120\" y=\"42\">right</text>")),
        ["near-miss 'left' / 'right': 2 px off one row (y 40 and 42)"]
    );
    assert_eq!(
        found(&pair(
            "<text x=\"160\" y=\"42\" text-anchor=\"end\">right</text>"
        )),
        Vec::<String>::new()
    );
    assert_eq!(
        found(&pair(
            "<text x=\"120\" y=\"42\" class=\"small\">right</text>"
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_figure_with_too_many_items_is_refused() {
    let dots = "<circle cx=\"10\" cy=\"10\" r=\"1\"/>\n".repeat(ITEMS_MAX + 1);
    let svg = format!("<svg viewBox=\"0 0 400 200\">{dots}</svg>");
    let geometry = read(&svg, &Half).expect("the figure reads");
    assert_eq!(
        check(&geometry),
        Err(TooManyItems {
            count: ITEMS_MAX + 1
        })
    );
}

#[test]
fn a_long_line_is_a_leader_only_from_a_caption_to_a_shape() {
    let part = "<rect x=\"150\" y=\"150\" width=\"20\" height=\"10\" class=\"thin\"/>\n";
    let caption = "<text x=\"160\" y=\"20\" text-anchor=\"middle\">far</text>\n";
    let leader = "<path d=\"M160.5 26 V150\" class=\"thin\"/>";
    assert_eq!(
        found(&format!("{part}{caption}{leader}")),
        ["leader-long the leader of 'far': 124 px long, 64 px at most"]
    );
    // to empty space, or from a caption to a caption, as a dimension line runs: no leader
    assert_eq!(found(&format!("{caption}{leader}")), Vec::<String>::new());
    let other = "<text x=\"160\" y=\"164\" text-anchor=\"middle\">near</text>\n";
    assert_eq!(
        found(&format!("{other}{caption}{leader}")),
        Vec::<String>::new()
    );
    // from a text inside a box, a node's: a connector, no leader
    let node = "<rect x=\"130\" y=\"4\" width=\"60\" height=\"24\" class=\"thin\"/>\n";
    assert_eq!(
        found(&format!("{node}{part}{caption}{leader}")),
        Vec::<String>::new()
    );
}

#[test]
fn a_leader_may_pass_the_pads_inside_the_part_it_ends_on() {
    let header = concat!(
        "<rect x=\"140\" y=\"60\" width=\"40\" height=\"12\" class=\"thin\"/>\n",
        "<circle cx=\"150\" cy=\"66\" r=\"2\" class=\"ink\"/>\n",
        "<circle cx=\"162\" cy=\"66\" r=\"2\" class=\"ink\"/>\n",
        "<text x=\"160\" y=\"20\" text-anchor=\"middle\">header</text>\n",
    );
    assert_eq!(
        found(&format!("{header}<path d=\"M160 26 V60\" class=\"thin\"/>")),
        Vec::<String>::new()
    );
    let grazing = "<circle cx=\"165\" cy=\"40\" r=\"2\" class=\"ink\"/>\n<path d=\"M160 26 V60\" class=\"thin\"/>";
    assert_eq!(
        found(&format!("{header}{grazing}")),
        ["leader-on-part the leader of 'header' / circle at 163,38: 3 px from it, 5 px at least"]
    );
}

#[test]
fn a_text_beside_a_shape_keeps_three_px_and_one_above_or_below_it() {
    let shape = "<rect x=\"100\" y=\"20\" width=\"60\" height=\"40\" class=\"thin\"/>\n";
    let text = |x: f64, y: f64| format!("{shape}<text x=\"{x}\" y=\"{y}\">ab</text>");
    assert_eq!(found(&text(84.0, 45.0)), Vec::<String>::new());
    assert_eq!(
        found(&text(86.0, 45.0)),
        ["text-near-shape rect at 100,20 / 'ab': 1 px from the shape's edge, 3 px at least"]
    );
    assert_eq!(found(&text(110.0, 71.9)), Vec::<String>::new());
    assert_eq!(
        found(&text(110.0, 70.9)),
        ["text-near-shape rect at 100,20 / 'ab': 0.5 px from the shape's edge, 1 px at least"]
    );
}

#[test]
fn a_text_in_a_slot_between_two_shapes_sits_centred_unless_set_to_a_column() {
    // two nodes, each holding a text: shapes without one are marks, whose labels sit by them
    let slot = concat!(
        "<rect x=\"20\" y=\"20\" width=\"60\" height=\"40\" class=\"thin\"/>\n",
        "<text x=\"50\" y=\"35\" text-anchor=\"middle\">L</text>\n",
        "<rect x=\"120\" y=\"20\" width=\"60\" height=\"40\" class=\"thin\"/>\n",
        "<text x=\"150\" y=\"35\" text-anchor=\"middle\">R</text>\n",
    );
    let text = |x: f64| format!("{slot}<text x=\"{x}\" y=\"45\">abcd</text>");
    assert_eq!(found(&text(87.0)), Vec::<String>::new());
    assert_eq!(
        found(&text(84.0)),
        ["off-centre 'abcd': 3 px left of the centre (4 px on its left, 10 px on its right)"]
    );
    let column = format!("{}\n<text x=\"84\" y=\"100\">efgh</text>", text(84.0));
    assert_eq!(found(&column), Vec::<String>::new());
}

#[test]
fn a_text_alone_in_its_box_sits_centred_unless_set_off_on_purpose() {
    let text = |x: f64| {
        format!(
            "<rect x=\"20\" y=\"20\" width=\"100\" height=\"40\" class=\"thin\"/>\n<text x=\"{x}\" y=\"45\" text-anchor=\"middle\">abcd</text>"
        )
    };
    assert_eq!(found(&text(70.0)), Vec::<String>::new());
    assert_eq!(
        found(&text(72.0)),
        ["off-centre 'abcd': 2 px right of the centre (39 px on its left, 35 px on its right)"]
    );
    assert_eq!(found(&text(80.0)), Vec::<String>::new());
}

#[test]
fn captions_of_parts_in_one_row_share_a_baseline() {
    let row = |dy: f64| {
        format!(
            concat!(
                "<rect x=\"20\" y=\"20\" width=\"40\" height=\"40\" class=\"thin\"/>\n",
                "<text x=\"40\" y=\"45\" text-anchor=\"middle\">R1</text>\n",
                "<rect x=\"120\" y=\"30\" width=\"40\" height=\"20\" class=\"thin\"/>\n",
                "<text x=\"140\" y=\"45\" text-anchor=\"middle\">R2</text>\n",
                "<text x=\"40\" y=\"75\" text-anchor=\"middle\">a</text>\n",
                "<text x=\"140\" y=\"{y}\" text-anchor=\"middle\">b</text>",
            ),
            y = 75.0 + dy,
        )
    };
    assert_eq!(found(&row(0.0)), Vec::<String>::new());
    assert_eq!(
        found(&row(-8.0)),
        ["caption-row 'a' / 'b': captions of parts in one row, baselines 8 px apart (y 75 and 67)"]
    );
    // a near miss of two captions is the caption rule's alone
    assert_eq!(
        found(&row(2.0)),
        ["caption-row 'a' / 'b': captions of parts in one row, baselines 2 px apart (y 75 and 77)"]
    );
    // a label under a wire names no part
    let wire = format!(
        "{}\n<path d=\"M60 40 H120\" class=\"line\"/>\n<text x=\"90\" y=\"52\" text-anchor=\"middle\">w</text>",
        row(0.0)
    );
    assert_eq!(found(&wire), Vec::<String>::new());
}
