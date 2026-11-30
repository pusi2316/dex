const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const SCALES: [&str; 5] = ["", "thousand", "million", "billion", "trillion"];

// A bare 4-digit number is only read as a year after one of these; "1500 steps" stays a quantity.
const YEAR_CONTEXT: [&str; 9] = ["in", "since", "by", "until", "till", "from", "during", "year", "of"];

// Turns a written reply into text the speech engine can read: markdown removed and
// numbers spelled out, because the engine silently skips anything it can't pronounce.
pub fn normalize(text: &str) -> String {
    let stripped = strip_markdown(text);
    let expanded = expand_numbers(&stripped);
    expanded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_markdown(text: &str) -> String {
    let mut sentences = Vec::new();
    let mut in_code_block = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        // Reading code aloud is noise; the full text stays visible in the log.
        if in_code_block {
            continue;
        }

        let line = strip_inline(&replace_urls(strip_line_prefix(line)));
        let line = line.trim();
        if !line.chars().any(|c| c.is_alphanumeric()) {
            continue;
        }

        // Each line becomes its own sentence so headings and list items get a pause.
        let ends_cleanly = line.ends_with(['.', '!', '?', ':', ';', ',', '…']);
        sentences.push(if ends_cleanly { line.to_string() } else { format!("{line}.") });
    }

    sentences.join(" ")
}

fn strip_line_prefix(line: &str) -> &str {
    let line = line.trim_start_matches('#').trim_start();
    let line = line.strip_prefix('>').map(str::trim_start).unwrap_or(line);
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return rest.trim_start();
        }
    }
    line
}

fn replace_urls(line: &str) -> String {
    line.split(' ')
        .map(|word| {
            let is_url = word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.");
            if !is_url {
                return word.to_string();
            }
            // Keep trailing punctuation so the sentence still ends properly.
            let trailing: String = word
                .chars()
                .rev()
                .take_while(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')'))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            format!("link{trailing}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_inline(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '[' => match parse_link(&chars, i) {
                Some((label, end)) => {
                    out.push_str(&label);
                    i = end;
                }
                None => i += 1,
            },
            '*' | '`' | '~' | '|' => i += 1,
            '_' => {
                out.push(' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}

// "[label](url)" -> (label, index after the closing parenthesis).
fn parse_link(chars: &[char], open: usize) -> Option<(String, usize)> {
    let close = chars[open..].iter().position(|&c| c == ']')? + open;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = chars[close + 1..].iter().position(|&c| c == ')')? + close + 1;
    Some((chars[open + 1..close].iter().collect(), end + 1))
}

struct Number {
    whole: String,
    fraction: Option<String>,
    grouped: bool,
    end: usize,
}

fn expand_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 32);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next_is_digit = chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        let spaced = i > 0 && chars[i - 1].is_whitespace() && chars.get(i + 1).is_some_and(|n| n.is_whitespace());

        if let (Some((singular, plural)), true) = (currency_names(c), next_is_digit) {
            let (words, end) = read_currency(&chars, i + 1, singular, plural);
            push_words(&mut out, &words);
            i = end;
            push_gap_before_letter(&mut out, &chars, i);
        } else if c == '-' && next_is_digit && starts_token(&chars, i) {
            push_words(&mut out, "minus");
            i += 1;
        } else if c.is_ascii_digit() {
            let (words, end) = read_quantity(&chars, i, &previous_word(&out));
            push_words(&mut out, &words);
            i = end;
            push_gap_before_letter(&mut out, &chars, i);
        } else if c == '&' {
            push_words(&mut out, "and");
            i += 1;
        } else if c == '+' && spaced {
            push_words(&mut out, "plus");
            i += 1;
        } else if c == '=' && spaced {
            push_words(&mut out, "equals");
            i += 1;
        } else if c == '%' {
            push_words(&mut out, "percent");
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }

    out
}

fn push_words(out: &mut String, words: &str) {
    if !out.is_empty() && !out.ends_with(|c: char| c.is_whitespace() || c == '(' || c == '"') {
        out.push(' ');
    }
    out.push_str(words);
}

// "5km" and "mp3" would otherwise run the spoken number into the letters.
fn push_gap_before_letter(out: &mut String, chars: &[char], next: usize) {
    if chars.get(next).is_some_and(|c| c.is_alphabetic()) {
        out.push(' ');
    }
}

fn starts_token(chars: &[char], i: usize) -> bool {
    i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '('
}

fn previous_word(out: &str) -> String {
    out.trim_end()
        .rsplit(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn currency_names(c: char) -> Option<(&'static str, &'static str)> {
    match c {
        '$' => Some(("dollar", "dollars")),
        '€' => Some(("euro", "euros")),
        '£' => Some(("pound", "pounds")),
        _ => None,
    }
}

fn read_currency(chars: &[char], start: usize, singular: &str, plural: &str) -> (String, usize) {
    let number = parse_number(chars, start);
    let amount = cardinal_from_digits(&number.whole);

    let words = match number.fraction.as_deref() {
        None => format!("{amount} {}", if number.whole == "1" { singular } else { plural }),
        Some("00") => format!("{amount} {plural}"),
        Some(cents) if cents.len() == 2 => {
            let cents: u64 = cents.parse().unwrap_or(0);
            format!("{amount} {plural} and {} {}", cardinal(cents), if cents == 1 { "cent" } else { "cents" })
        }
        Some(fraction) => format!("{} {plural}", decimal_words(&number.whole, fraction)),
    };

    (words, number.end)
}

fn read_quantity(chars: &[char], start: usize, previous: &str) -> (String, usize) {
    let (first, end) = read_single(chars, start, previous);

    let dash = matches!(chars.get(end), Some('-') | Some('–'));
    if dash && chars.get(end + 1).is_some_and(|c| c.is_ascii_digit()) {
        let (second, second_end) = read_single(chars, end + 1, "");
        return (format!("{first} to {second}"), second_end);
    }

    (first, end)
}

fn read_single(chars: &[char], start: usize, previous: &str) -> (String, usize) {
    let number = parse_number(chars, start);
    let mut end = number.end;

    let mut words = if let Some(fraction) = &number.fraction {
        decimal_words(&number.whole, fraction)
    } else if let (Some(suffix_end), Ok(n)) = (ordinal_suffix_end(chars, end), number.whole.parse::<u64>()) {
        end = suffix_end;
        ordinal(n)
    } else if is_year(&number, previous) {
        year_words(number.whole.parse().unwrap_or(0))
    } else {
        cardinal_from_digits(&number.whole)
    };

    if chars.get(end) == Some(&'%') {
        words.push_str(" percent");
        end += 1;
    }

    (words, end)
}

fn parse_number(chars: &[char], start: usize) -> Number {
    let mut whole = String::new();
    let mut grouped = false;
    let mut i = start;

    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            whole.push(c);
            i += 1;
        } else if c == ',' && is_thousands_group(chars, i) {
            grouped = true;
            i += 1;
        } else {
            break;
        }
    }

    // A '.' only starts a decimal when a digit follows; otherwise it ends the sentence.
    let mut fraction = None;
    if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
        let mut digits = String::new();
        i += 1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            digits.push(chars[i]);
            i += 1;
        }
        fraction = Some(digits);
    }

    Number { whole, fraction, grouped, end: i }
}

fn is_thousands_group(chars: &[char], comma: usize) -> bool {
    chars[comma + 1..].iter().take_while(|c| c.is_ascii_digit()).count() == 3
}

fn ordinal_suffix_end(chars: &[char], at: usize) -> Option<usize> {
    let suffix: String = chars.get(at..at + 2)?.iter().collect::<String>().to_lowercase();
    let known = matches!(suffix.as_str(), "st" | "nd" | "rd" | "th");
    let word_ends = !chars.get(at + 2).is_some_and(|c| c.is_alphabetic());
    (known && word_ends).then_some(at + 2)
}

fn is_year(number: &Number, previous: &str) -> bool {
    let value: u32 = number.whole.parse().unwrap_or(0);
    number.whole.len() == 4
        && !number.grouped
        && (1100..=2099).contains(&value)
        && YEAR_CONTEXT.contains(&previous)
}

fn year_words(year: u32) -> String {
    if year == 2000 {
        return "two thousand".to_string();
    }
    if (2001..=2009).contains(&year) {
        return format!("two thousand {}", ONES[(year % 10) as usize]);
    }

    let (century, rest) = (u64::from(year / 100), u64::from(year % 100));
    match rest {
        0 => format!("{} hundred", below_thousand(century)),
        1..=9 => format!("{} oh {}", below_thousand(century), ONES[rest as usize]),
        _ => format!("{} {}", below_thousand(century), below_thousand(rest)),
    }
}

fn decimal_words(whole: &str, fraction: &str) -> String {
    format!("{} point {}", cardinal_from_digits(whole), digits_to_words(fraction))
}

// Leading zeros ("007") and values past a trillion are read digit by digit.
fn cardinal_from_digits(digits: &str) -> String {
    let leading_zero = digits.len() > 1 && digits.starts_with('0');
    match digits.parse::<u64>() {
        Ok(n) if !leading_zero && n < 1_000_000_000_000_000 => cardinal(n),
        _ => digits_to_words(digits),
    }
}

fn digits_to_words(digits: &str) -> String {
    digits
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| ONES[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

// Space instead of a hyphen ("twenty one"): it sounds the same and every word is then
// a plain dictionary word for the engine.
fn below_thousand(n: u64) -> String {
    let mut parts = Vec::new();
    if n >= 100 {
        parts.push(format!("{} hundred", ONES[(n / 100) as usize]));
    }
    let rest = n % 100;
    if rest >= 20 {
        parts.push(TENS[(rest / 10) as usize].to_string());
        if rest % 10 != 0 {
            parts.push(ONES[(rest % 10) as usize].to_string());
        }
    } else if rest > 0 {
        parts.push(ONES[rest as usize].to_string());
    }
    parts.join(" ")
}

fn cardinal(n: u64) -> String {
    if n == 0 {
        return "zero".to_string();
    }

    let mut groups = Vec::new();
    let mut rest = n;
    let mut scale = 0;
    while rest > 0 {
        let chunk = rest % 1000;
        if chunk > 0 {
            let words = below_thousand(chunk);
            groups.push(if SCALES[scale].is_empty() {
                words
            } else {
                format!("{words} {}", SCALES[scale])
            });
        }
        rest /= 1000;
        scale += 1;
    }

    groups.reverse();
    groups.join(" ")
}

fn ordinal(n: u64) -> String {
    let words = cardinal(n);
    match words.rsplit_once(' ') {
        Some((head, last)) => format!("{head} {}", ordinal_word(last)),
        None => ordinal_word(&words),
    }
}

fn ordinal_word(word: &str) -> String {
    match word {
        "one" => "first".to_string(),
        "two" => "second".to_string(),
        "three" => "third".to_string(),
        "five" => "fifth".to_string(),
        "eight" => "eighth".to_string(),
        "nine" => "ninth".to_string(),
        "twelve" => "twelfth".to_string(),
        w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
        w => format!("{w}th"),
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    fn check(cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(normalize(input), *expected, "input: {input:?}");
        }
    }

    #[test]
    fn plain_text_is_untouched_apart_from_a_final_period() {
        check(&[("Hello there, how are you?", "Hello there, how are you?"), ("No ending", "No ending.")]);
    }

    #[test]
    fn integers_ranges_and_separators() {
        check(&[
            ("I have 3 apples", "I have three apples."),
            ("about 100-200 people", "about one hundred to two hundred people."),
            ("1,234 items", "one thousand two hundred thirty four items."),
            ("1,000,000", "one million."),
            ("0 left", "zero left."),
            ("007", "zero zero seven."),
            ("1000000000000000 dollars", "one zero zero zero zero zero zero zero zero zero zero zero zero zero zero zero dollars."),
        ]);
    }

    #[test]
    fn decimals_percentages_and_negatives() {
        check(&[
            ("pi is 3.14", "pi is three point one four."),
            ("50% done", "fifty percent done."),
            ("10-20% off", "ten to twenty percent off."),
            ("it was -5 degrees", "it was minus five degrees."),
            ("3.5%", "three point five percent."),
        ]);
    }

    #[test]
    fn a_full_stop_after_a_number_ends_the_sentence_instead_of_starting_a_decimal() {
        check(&[("I counted 12. Then I stopped.", "I counted twelve. Then I stopped.")]);
    }

    #[test]
    fn currency() {
        check(&[
            ("$5", "five dollars."),
            ("$1", "one dollar."),
            ("$5.50", "five dollars and fifty cents."),
            ("$5.00", "five dollars."),
            ("€20", "twenty euros."),
            ("£1.01", "one pounds and one cent."),
        ]);
    }

    #[test]
    fn ordinals() {
        check(&[
            ("the 1st", "the first."),
            ("22nd place", "twenty second place."),
            ("3rd", "third."),
            ("11th", "eleventh."),
            ("12th", "twelfth."),
            ("20th", "twentieth."),
            ("101st", "one hundred first."),
        ]);
    }

    #[test]
    fn years_only_after_a_year_word() {
        check(&[
            ("in 2026", "in twenty twenty six."),
            ("since 1999", "since nineteen ninety nine."),
            ("in 2005", "in two thousand five."),
            ("in 2000", "in two thousand."),
            ("in 1905", "in nineteen oh five."),
            ("in 1900", "in nineteen hundred."),
            ("I walked 2026 steps", "I walked two thousand twenty six steps."),
            ("in 2026.", "in twenty twenty six."),
        ]);
    }

    #[test]
    fn numbers_stuck_to_letters_are_separated() {
        check(&[("mp3 files", "mp three files."), ("5km run", "five km run.")]);
    }

    #[test]
    fn symbols() {
        check(&[("Tom & Jerry", "Tom and Jerry."), ("1 + 1 = 2", "one plus one equals two.")]);
    }

    #[test]
    fn markdown_is_removed() {
        check(&[
            ("**Bold** and `code` here", "Bold and code here."),
            ("## Title\nBody text", "Title. Body text."),
            ("- one\n- two", "one. two."),
            ("* first\n* second", "first. second."),
            ("1. First\n2. Second", "one. First. two. Second."),
            ("> quoted words", "quoted words."),
            ("snake_case_name", "snake case name."),
        ]);
    }

    #[test]
    fn links_become_their_label_and_bare_urls_become_the_word_link() {
        check(&[
            ("See [the docs](https://example.com/x) now", "See the docs now."),
            ("Visit https://example.com/a. Thanks", "Visit link. Thanks."),
        ]);
    }

    #[test]
    fn code_blocks_and_rules_are_dropped() {
        check(&[("Before\n```rust\nlet x = 1;\n```\nAfter", "Before. After."), ("Hi\n---\nBye", "Hi. Bye.")]);
    }

    #[test]
    fn empty_and_whitespace_input_gives_nothing() {
        check(&[("", ""), ("   \n  ", "")]);
    }
}
