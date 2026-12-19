//! The quest tracker (ENGINE-AUTHORED: the original client has none): the
//! followed mission or quest, its next step and the way there. Both
//! interfaces draw it from this value, each in its own style.

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Tracker {
    pub title: String,
    pub text: String,
    /// The way there ("Exit to ... 120m north").
    pub way: Option<String>,
}
impl Tracker {
    /// What the layout editor places while nothing is tracked.
    pub fn sample() -> Self {
        Self {
            title: "Quest tracker".into(),
            text: "The next step of the quest you follow.".into(),
            way: Some("The way there".into()),
        }
    }
}
/// The most rows the step's text takes before it is cut.
pub const TEXT_ROWS: usize = 4;
/// The most rows the way takes.
pub const WAY_ROWS: usize = 2;

/// At most `rows` of `lines`; a cut text runs on past its last row, which
/// `fit` then ends with an ellipsis.
pub(crate) fn cut(
    mut lines: Vec<String>,
    rows: usize,
    fit: impl Fn(&str) -> String,
) -> Vec<String> {
    if lines.len() > rows {
        let more = format!("{} {}", lines[rows - 1], lines[rows]);
        lines.truncate(rows);
        lines[rows - 1] = fit(&more);
    }
    lines
}
