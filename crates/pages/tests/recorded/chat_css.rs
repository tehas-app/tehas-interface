//! `chat.css` as industry recorded it, brought to ours. The file tests of the
//! server and of the program read it, as `ticket_css.rs` beside it.

/// `chat.css` as industry recorded it, less the rules of the achievements
/// panel: they left this repository first (tehas-app/tehas-industry#3128), and
/// the recorded answers are industry's file, not edited here. This and [`with_no_answer`] are the
/// differences allowed. It goes at the sync that brings a recording without the
/// panel: then a cut finds nothing and fails.
pub fn without_achievements(css: &str) -> String {
    let (head, rest) = css
        .split_once("/* The achievements panel.")
        .expect("the recorded sheet has no achievements panel: drop this difference");
    let (_, tail) = rest
        .split_once("@media (max-width: 900px)")
        .expect("the narrow page's rules follow the panel's");
    let tail = format!("@media (max-width: 900px){tail}");
    let (gone, kept): (Vec<&str>, Vec<&str>) = tail
        .split_inclusive('\n')
        .partition(|line| line.starts_with("  .ach-"));
    assert_eq!(
        gone.len(),
        3,
        "the panel's rules on a narrow page: {gone:?}"
    );
    format!("{head}{}", kept.concat())
}

/// `css` with the rule of what a message without an answer says
/// (tehas-app/tehas-industry#3367), which industry's pages do not have. It goes
/// at the sync that brings a recording with the rule: then it is there twice.
pub fn with_no_answer(css: &str) -> String {
    let rule = ".msg .left { margin-top: 6px; font-size: max(var(--type-small), 12px); color: var(--text-quiet); }\n";
    let (head, rest) = css
        .split_once(".ask { background")
        .expect("the rules of a question follow those of a program's message");
    format!("{head}{rule}.ask {{ background{rest}")
}
