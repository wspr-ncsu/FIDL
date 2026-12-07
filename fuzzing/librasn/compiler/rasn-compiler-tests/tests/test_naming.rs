fn to_rust_snake_case(input: &str) -> String {
    let input = input.replace('-', "_");
    let mut lowercase = String::with_capacity(input.len());
    let mut prev_char: Option<char> = None;

    let peekable = &mut input.chars().peekable();
    while let Some(c) = peekable.next() {
        if c.is_lowercase() || c == '_' || c.is_numeric() {
            lowercase.push(c);
        } else {
            // Before adding an uppercase character (converted to lowercase),
            // insert underscore if:
            // 1. Previous character was lowercase, OR
            // 2. Previous character was uppercase AND next character is lowercase
            //    (meaning this uppercase ends a sequence and starts a new word)
            if let Some(prev) = prev_char {
                if prev.is_lowercase()
                    || (prev.is_uppercase()
                        && peekable.peek().is_some_and(|next| next.is_lowercase()))
                {
                    lowercase.push('_');
                }
            }
            lowercase.push(c.to_ascii_lowercase());
        }
        prev_char = Some(c);
    }
    lowercase
}

fn to_rust_title_case(input: &str) -> String {
    let mut input = input.replace('-', "_");
    let input = input.drain(..).fold(String::new(), |mut acc, c| {
        if acc.is_empty() && c.is_lowercase() {
            acc.push(c.to_ascii_uppercase());
        } else if acc.ends_with('_') {
            acc.pop();
            acc.push(c.to_ascii_uppercase());
        } else {
            acc.push(c);
        }
        acc
    });
    input
}

fn default_method_name(parent_name: &str, field_name: &str) -> String {
    let rust_parent = to_rust_title_case(parent_name);
    format!(
        "{}_{}_default",
        to_rust_snake_case(&rust_parent),
        to_rust_snake_case(field_name)
    )
}

#[test]
fn test_naming_conventions() {
    let parent = "Q-OffsetRangeList";
    let field = "rsrpOffsetSSB";

    assert_eq!(to_rust_title_case(parent), "QOffsetRangeList");
    assert_eq!(
        to_rust_snake_case(&to_rust_title_case(parent)),
        "q_offset_range_list"
    );
    assert_eq!(
        default_method_name(parent, field),
        "q_offset_range_list_rsrp_offset_ssb_default"
    );

    let parent2 = "QOffsetRangeList";
    assert_eq!(to_rust_title_case(parent2), "QOffsetRangeList");
    assert_eq!(
        to_rust_snake_case(&to_rust_title_case(parent2)),
        "q_offset_range_list"
    );

    // Testing the failing case hypothesis
    // If to_rust_snake_case is applied directly to "Q-OffsetRangeList" (replacing - with _)
    // "Q_OffsetRangeList" -> "q_offset_range_list"
    assert_eq!(to_rust_snake_case(parent), "q_offset_range_list");
}
