use scterra::paste::clean_pasted;

#[test]
fn decodes_known_entities_once() {
    assert_eq!(
        clean_pasted("How does access affect people&#39;s daily lives?"),
        "How does access affect people's daily lives?"
    );
    assert_eq!(
        clean_pasted("Fish &amp; chips &ndash; &quot;cheap&quot; &#x2014; &copy;"),
        "Fish & chips – \"cheap\" — ©"
    );
    assert_eq!(clean_pasted("&AMP;lt; &#X1F642; &#128578;"), "&lt; 🙂 🙂");
}

#[test]
fn leaves_code_unknown_entities_and_invalid_code_points_alone() {
    assert_eq!(clean_pasted("<p>&amp;</p>"), "<p>&amp;</p>");
    assert_eq!(clean_pasted("```\n&amp;\n```"), "```\n&amp;\n```");
    assert_eq!(
        clean_pasted("&notathing; &#0; &#xd800; &#x110000; &#00000001; &#x0000020; &#+32;"),
        "&notathing; &#0; &#xd800; &#x110000; &#00000001; &#x0000020; &#+32;"
    );
    assert_eq!(clean_pasted("<br/>&amp;"), "<br/>&");
    assert_eq!(clean_pasted("<x\u{feff} &amp;"), "<x &amp;");
}

#[test]
fn drops_invisible_characters_and_extra_blank_lines() {
    assert_eq!(
        clean_pasted("a\u{200b}b\u{a0}c\r\n\r\n\r\n\r\nd  \n"),
        "ab c\n\nd\n"
    );
    assert_eq!(
        clean_pasted("日本語&#8203;\r\u{2060}\n\t\n  \rねこ\u{a0} \t"),
        "日本語\n\nねこ  \t"
    );
    assert_eq!(clean_pasted("\n \t\n \t\nend  "), "\n\nend  ");
}
