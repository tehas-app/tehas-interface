//! `ticket.css` as industry recorded it, brought to ours: the one difference
//! allowed between the recorded answers, which are industry's file and not
//! edited here, and the sheet the rules of the ticket's chat left first
//! (tehas-app/tehas-industry#3129). The file tests of the server and of the
//! program read it. It goes at the sync that brings a recording without the
//! chat: then a rule named here is not found, and it fails.

/// How the lines that went begin, each with how many there are.
const GONE: [(&str, usize); 17] = [
    (".tk-msg.them {", 1),
    (".tk-propose {", 1),
    (".tk-thinking {", 1),
    (".tk-log", 2),
    (".tk-nolog", 1),
    (".tk-walk ", 1),
    (".tk-edit ", 2),
    (".tk-changing", 3),
    ("/* \"Add to logbook\": the comment to read", 1),
    (".tk-dlg", 9),
    (".tk-ro ", 1),
    ("/* Attaching files: the button", 1),
    ("   as chips, and a sent file in", 1),
    (".tk-row .tk-attach", 1),
    (".tk-files", 4),
    (".tk-chip-", 2),
    (".tk-file ", 2),
];

/// What stands otherwise: the recorded words, then ours.
const CHANGED: [(&str, &str); 11] = [
    (
        "/* The lines above the chat: worked on",
        "/* The lines above the activity: worked on",
    ),
    (
        "/* The chat: the one place to act. */",
        "/* The activity (.tk-chat): the presses, the history and the place to act. */",
    ),
    (
        ".tk-reason button.quiet",
        ".tk-row button:disabled { opacity: 0.5; cursor: default; }\n.tk-reason button.quiet",
    ),
    (
        ".tk-row { display: flex; gap: 8px; align-items: flex-end; }",
        ".tk-row { display: flex; flex-wrap: wrap; gap: 8px; justify-content: flex-end; }",
    ),
    (
        ".tk-row textarea { flex: 1; min-width: 0;",
        ".tk-row textarea { flex: 1 1 100%; min-width: 0;",
    ),
    // The logbook's box has two rows.
    ("the box stays one line and", "the box stays two lines and"),
    // The empty line the dialog's rules had after them.
    (
        "color: var(--text-warm); }\n\n\n",
        "color: var(--text-warm); }\n\n",
    ),
    (
        "/* The logbook: a plain read-only list, no bubbles, no buttons. */",
        "/* The logbook: a plain list, no bubbles, and the box that adds to it. */",
    ),
    (
        ".tk-msg, .tk-question, .tk-propose { max-width",
        ".tk-msg, .tk-question { max-width",
    ),
    (
        "/* The chat holds every form",
        "/* The activity holds every form",
    ),
    // The empty line the files' rules had before them, at the sheet's end.
    (
        "[hidden] { display: none; }\n\n",
        "[hidden] { display: none; }\n",
    ),
];

/// The recorded sheet less the chat's rules.
pub fn without_the_chat(recorded: &str) -> String {
    let mut css = recorded.to_owned();
    for (start, times) in GONE {
        let (gone, kept): (Vec<&str>, Vec<&str>) = css
            .split_inclusive('\n')
            .partition(|line| line.starts_with(start));
        assert_eq!(
            gone.len(),
            times,
            "the recorded sheet's {start}: drop this difference"
        );
        css = kept.concat();
    }
    for (theirs, ours) in CHANGED {
        assert_eq!(css.matches(theirs).count(), 1, "the recorded {theirs}");
        css = css.replace(theirs, ours);
    }
    css
}
