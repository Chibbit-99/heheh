use scterra::ui_class_names::{
    ClassName::{Group, Text, When},
    cx,
};

#[test]
fn composes_base_state_and_caller_classes_in_order() {
    let caller = String::from("from-caller");
    assert_eq!(
        cx(&[
            Text("inline-flex shrink-0"),
            When(false, "opacity-50"),
            When(true, "bg-accent text-text"),
            Text(&caller),
        ]),
        "inline-flex shrink-0 bg-accent text-text from-caller"
    );
}

#[test]
fn flattens_groups_without_adding_separators_for_omissions() {
    assert_eq!(
        cx(&[
            Group(&[]),
            Text("first"),
            Group(&[
                When(false, "ignored"),
                Group(&[When(true, "second"), Text("")]),
                Text("third"),
            ]),
            Group(&[When(true, ""), When(false, "ignored")]),
            Text("last"),
        ]),
        "first second third last"
    );
    assert_eq!(cx(&[]), "");
    assert_eq!(cx(&[Text(""), Group(&[When(false, "ignored")])]), "");
}

#[test]
fn preserves_duplicates_whitespace_and_non_ascii_fragments() {
    assert_eq!(
        cx(&[Text("  marker\t"), Text("marker"), Text(" "), Text("模式")]),
        "  marker\t marker   模式"
    );
}
