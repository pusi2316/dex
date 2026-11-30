use super::lexicon::Lexicon;

// Needed to tell a vowel from a consonant before a suffix ("wait" + "ing" flaps the t).
const VOWELS: &str = "AIOWYaæɑɔəɛɜɚɪiʊuʌeoɐᵻᵊ";

// Letter names in the lexicon's own phoneme spelling, A to Z, for reading acronyms aloud.
const LETTER_NAMES: [&str; 26] = [
    "ˈA", "bˈi", "sˈi", "dˈi", "ˈi", "ˈɛf", "ʤˈi", "ˈAʧ", "ˈI", "ʤˈA", "kˈA", "ˈɛl", "ˈɛm", "ˈɛn", "ˈO", "pˈi",
    "kjˈu", "ˈɑɹ", "ˈɛs", "tˈi", "jˈu", "vˈi", "dˈʌbᵊlju", "ˈɛks", "wˈI", "zˈi",
];

pub struct Phonemized {
    // One phoneme string per sentence, e.g. "həlˈO, wˈɜɹld!".
    pub sentences: Vec<String>,
    // Lowercased words that no rule could pronounce; they are skipped in the audio.
    pub unknown: Vec<String>,
}

pub struct Phonemizer {
    lexicon: Lexicon,
}

enum Token {
    Word(String),
    Punct(char),
}

#[derive(Clone, Copy)]
enum Suffix {
    S,
    Ed,
    Ing,
}

impl Phonemizer {
    pub fn new(lexicon: Lexicon) -> Self {
        Phonemizer { lexicon }
    }

    pub fn phonemize(&self, text: &str) -> Phonemized {
        let mut sentences = Vec::new();
        let mut unknown = Vec::new();
        let mut current = String::new();

        for token in tokenize(text) {
            match token {
                Token::Word(raw) => match self.word(&raw) {
                    Some(phonemes) => {
                        if !current.is_empty() {
                            current.push(' ');
                        }
                        current.push_str(&phonemes);
                    }
                    None => unknown.push(raw.to_lowercase()),
                },
                Token::Punct(mark) => {
                    // Punctuation is attached to the word before it; a leading or doubled
                    // mark (a stray "..") carries nothing and is dropped.
                    if current.is_empty() || current.ends_with(is_punctuation) {
                        continue;
                    }
                    current.push(mark);
                    if matches!(mark, '.' | '!' | '?' | '…') {
                        sentences.push(std::mem::take(&mut current));
                    }
                }
            }
        }
        if !current.is_empty() {
            sentences.push(current);
        }

        Phonemized { sentences, unknown }
    }

    fn word(&self, raw: &str) -> Option<String> {
        let lower = raw.to_lowercase();
        if let Some(phonemes) = self.lexicon.get(&lower) {
            return Some(phonemes.to_string());
        }
        if lower.contains('-') {
            return self.hyphenated(&lower);
        }

        // Cheapest and most reliable rule first; compounding is a guess, so it goes last.
        self.inflect(&lower)
            .or_else(|| acronym(raw))
            .or_else(|| self.compound(&lower))
    }

    fn hyphenated(&self, word: &str) -> Option<String> {
        let parts: Option<Vec<String>> = word
            .split('-')
            .filter(|part| !part.is_empty())
            .map(|part| self.word(part))
            .collect();
        parts.map(|parts| parts.join(" "))
    }

    // A word the lexicon lacks but whose stem it has: "conversations", "populated", "November's".
    pub fn inflect(&self, word: &str) -> Option<String> {
        for (stem, suffix) in stem_candidates(word) {
            if stem.chars().count() < 3 {
                continue;
            }
            if let Some(phonemes) = self.lexicon.get(&stem) {
                return Some(match suffix {
                    Suffix::S => add_s(phonemes),
                    Suffix::Ed => add_ed(phonemes),
                    Suffix::Ing => add_ing(phonemes),
                });
            }
        }
        None
    }

    // "plugin" -> "plug" + "in". There is no rule for where to cut, so the split with the
    // longest shorter half wins, and the second half gives up its main stress as English
    // compounds stress the first part.
    fn compound(&self, word: &str) -> Option<String> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 6 || !chars.iter().all(|c| c.is_alphabetic()) {
            return None;
        }

        let mut best: Option<(usize, String)> = None;
        for split in 2..=chars.len() - 2 {
            let first: String = chars[..split].iter().collect();
            let second: String = chars[split..].iter().collect();
            let (shorter, longer) = (split.min(chars.len() - split), split.max(chars.len() - split));
            if shorter == 2 && longer < 4 {
                continue;
            }
            let (Some(a), Some(b)) = (self.lexicon.get(&first), self.lexicon.get(&second)) else {
                continue;
            };
            if best.as_ref().is_none_or(|(score, _)| shorter > *score) {
                best = Some((shorter, format!("{a}{}", b.replace('ˈ', "ˌ"))));
            }
        }

        best.map(|(_, phonemes)| phonemes)
    }
}

fn tokenize(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut word = String::new();

    for (i, &c) in chars.iter().enumerate() {
        let c = if c == '’' { '\'' } else { c };
        let next_is_letter = chars.get(i + 1).is_some_and(|n| n.is_alphabetic());
        let joins_word = !word.is_empty() && next_is_letter && (c == '\'' || c == '-');

        if c.is_alphabetic() || joins_word {
            word.push(c);
            continue;
        }

        if !word.is_empty() {
            tokens.push(Token::Word(std::mem::take(&mut word)));
        }
        if matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '—' | '…') {
            tokens.push(Token::Punct(c));
        }
    }
    if !word.is_empty() {
        tokens.push(Token::Word(word));
    }

    tokens
}

fn is_punctuation(c: char) -> bool {
    matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '—' | '…')
}

// "API" -> letter names; a trailing lowercase s makes it plural ("APIs").
fn acronym(raw: &str) -> Option<String> {
    let (letters, plural) = match raw.strip_suffix('s') {
        Some(letters) if letters.len() >= 2 => (letters, true),
        _ => (raw, false),
    };
    if !(2..=6).contains(&letters.len()) || !letters.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }

    let spelled = letters
        .chars()
        .map(|c| LETTER_NAMES[(c as u8 - b'A') as usize])
        .collect::<Vec<_>>()
        .join(" ");
    Some(if plural { add_s(&spelled) } else { spelled })
}

// Possible base words, most likely first. The order mirrors what reproduced the stock
// lexicon's own inflections best when measured.
fn stem_candidates(word: &str) -> Vec<(String, Suffix)> {
    let mut out = Vec::new();

    if let Some(stem) = word.strip_suffix("'s") {
        out.push((stem.to_string(), Suffix::S));
    }
    if let Some(stem) = word.strip_suffix("ies") {
        out.push((format!("{stem}y"), Suffix::S));
    }
    if let Some(stem) = word.strip_suffix("es") {
        out.push((stem.to_string(), Suffix::S));
    }
    if !word.ends_with("ss") {
        if let Some(stem) = word.strip_suffix('s') {
            out.push((stem.to_string(), Suffix::S));
        }
    }

    if let Some(stem) = word.strip_suffix("ied") {
        out.push((format!("{stem}y"), Suffix::Ed));
    }
    if let Some(stem) = word.strip_suffix("ed") {
        out.push((format!("{stem}e"), Suffix::Ed));
        out.push((stem.to_string(), Suffix::Ed));
        if let Some(single) = undouble(stem) {
            out.push((single, Suffix::Ed));
        }
    }

    if let Some(base) = word.strip_suffix("ing") {
        out.push((format!("{base}e"), Suffix::Ing));
        out.push((base.to_string(), Suffix::Ing));
        if let Some(single) = undouble(base) {
            out.push((single, Suffix::Ing));
        }
    }

    out
}

// "stopp" -> "stop": a doubled final consonant added before -ed / -ing.
fn undouble(stem: &str) -> Option<String> {
    let mut chars = stem.chars().rev();
    let (last, before) = (chars.next()?, chars.next()?);
    (last == before && "bdfgklmnprstz".contains(last)).then(|| stem[..stem.len() - last.len_utf8()].to_string())
}

fn last_phoneme(phonemes: &str) -> Option<char> {
    phonemes.chars().rev().find(|c| !matches!(c, 'ˈ' | 'ˌ'))
}

fn add_s(phonemes: &str) -> String {
    match last_phoneme(phonemes) {
        Some(last) if "ptkfθ".contains(last) => format!("{phonemes}s"),
        Some(last) if "szʃʒʧʤ".contains(last) => format!("{phonemes}ᵻz"),
        _ => format!("{phonemes}z"),
    }
}

fn add_ed(phonemes: &str) -> String {
    match last_phoneme(phonemes) {
        Some(last) if "pkfθʃsʧ".contains(last) => format!("{phonemes}t"),
        Some('d') | Some('t') => format!("{}ᵻd", flap(phonemes)),
        _ => format!("{phonemes}d"),
    }
}

fn add_ing(phonemes: &str) -> String {
    format!("{}ɪŋ", flap(phonemes))
}

// American English turns a t between vowels into a soft flap: "wait" + "ing" is "wˈAɾɪŋ".
fn flap(phonemes: &str) -> String {
    let chars: Vec<char> = phonemes.chars().collect();
    match chars.as_slice() {
        [.., before, 't'] if VOWELS.contains(*before) => {
            let mut flapped: String = chars[..chars.len() - 1].iter().collect();
            flapped.push('ɾ');
            flapped
        }
        _ => phonemes.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Lexicon, Phonemizer};

    const FIXTURE: &str = "\
hello h ə l ˈ O
world w ˈ ɜ ɹ l d
test t ˈ ɛ s t
note n ˈ O t
file f ˈ I l
box b ˈ ɑ k s
church ʧ ˈ ɜ ɹ ʧ
walk w ˈ ɔ k
play p l ˈ A
study s t ˈ ʌ d i
stop s t ˈ ɑ p
run ɹ ˈ ʌ n
wait w ˈ A t
plug p l ˈ ʌ ɡ
in ˈ ɪ n
ever ˈ ɛ v ɚ
";

    fn phonemizer() -> Phonemizer {
        Phonemizer::new(Lexicon::from_text(FIXTURE))
    }

    fn word(w: &str) -> Option<String> {
        phonemizer().word(w)
    }

    #[test]
    fn stock_words_are_looked_up_case_insensitively() {
        assert_eq!(word("Hello").as_deref(), Some("həlˈO"));
    }

    #[test]
    fn plurals_and_possessives() {
        assert_eq!(word("tests").as_deref(), Some("tˈɛsts"));
        assert_eq!(word("files").as_deref(), Some("fˈIlz"));
        assert_eq!(word("boxes").as_deref(), Some("bˈɑksᵻz"));
        assert_eq!(word("churches").as_deref(), Some("ʧˈɜɹʧᵻz"));
        assert_eq!(word("studies").as_deref(), Some("stˈʌdiz"));
        assert_eq!(word("test's").as_deref(), Some("tˈɛsts"));
    }

    #[test]
    fn past_tense_including_the_flap_and_doubled_consonants() {
        assert_eq!(word("walked").as_deref(), Some("wˈɔkt"));
        assert_eq!(word("played").as_deref(), Some("plˈAd"));
        assert_eq!(word("tested").as_deref(), Some("tˈɛstᵻd"));
        assert_eq!(word("stopped").as_deref(), Some("stˈɑpt"));
        assert_eq!(word("waited").as_deref(), Some("wˈAɾᵻd"));
    }

    #[test]
    fn progressive_forms() {
        assert_eq!(word("testing").as_deref(), Some("tˈɛstɪŋ"));
        assert_eq!(word("running").as_deref(), Some("ɹˈʌnɪŋ"));
        assert_eq!(word("waiting").as_deref(), Some("wˈAɾɪŋ"));
        assert_eq!(word("noting").as_deref(), Some("nˈOɾɪŋ"));
    }

    #[test]
    fn compounds_stress_the_first_part() {
        assert_eq!(word("plugin").as_deref(), Some("plˈʌɡˌɪn"));
        assert_eq!(word("evernote").as_deref(), Some("ˈɛvɚnˌOt"));
    }

    #[test]
    fn hyphenated_words_are_read_part_by_part() {
        assert_eq!(word("plug-in").as_deref(), Some("plˈʌɡ ˈɪn"));
        assert_eq!(word("plug-zzzz"), None);
    }

    #[test]
    fn acronyms_are_spelled_and_can_be_plural() {
        assert_eq!(word("API").as_deref(), Some("ˈA pˈi ˈI"));
        assert_eq!(word("APIs").as_deref(), Some("ˈA pˈi ˈIz"));
        assert_eq!(word("Zzzz"), None);
    }

    #[test]
    fn a_word_without_any_rule_is_unknown_and_left_out() {
        let result = phonemizer().phonemize("Hello zzzz world");
        assert_eq!(result.sentences, vec!["həlˈO wˈɜɹld"]);
        assert_eq!(result.unknown, vec!["zzzz"]);
    }

    #[test]
    fn punctuation_stays_attached_and_sentences_are_split() {
        let result = phonemizer().phonemize("Hello, world! Test.");
        assert_eq!(result.sentences, vec!["həlˈO, wˈɜɹld!", "tˈɛst."]);
    }

    #[test]
    fn stray_and_repeated_punctuation_is_dropped() {
        let result = phonemizer().phonemize(", Hello... world");
        assert_eq!(result.sentences, vec!["həlˈO.", "wˈɜɹld"]);
    }

    #[test]
    fn curly_apostrophes_match_straight_ones() {
        assert_eq!(phonemizer().phonemize("test’s").sentences, vec!["tˈɛsts"]);
    }

    #[test]
    fn empty_text_gives_no_sentences() {
        assert!(phonemizer().phonemize("  ").sentences.is_empty());
    }

    // Two real Sonnet replies from a session; before the rules, five words in them were skipped.
    const REAL_REPLIES: &str = "I don't have access to any notes, files, or personal data associated with you. \
        I don't have memory of past conversations or a database of your notes to search through. \
        If you're asking because you're using some app or integration that connects me to a notes system, \
        let me know more about the setup you're using, and I can try to help troubleshoot. \
        Otherwise, you'll want to check directly in whatever app or service you use for note-taking \
        (like Notion, Apple Notes, Google Keep, Evernote, etc.) and search or filter by November's date. \
        Use the search function and search for November or search by date patterns if your notes are dated. \
        If you use daily notes with a date format, you can navigate via the Calendar plugin if you have it \
        installed, or just browse your file explorer by filename. If you copy and paste the text from your \
        November notes here, I can help you summarize, analyze, organize, or search through them.";

    #[test]
    #[ignore]
    fn real_replies_leave_no_word_unpronounced() {
        let dir = std::env::var("TTS_MODEL_DIR").expect("set TTS_MODEL_DIR");
        let path = std::path::PathBuf::from(dir).join("lexicon-us-en.txt");
        let phonemizer = Phonemizer::new(Lexicon::load(&[path.as_path()]).unwrap());

        let result = phonemizer.phonemize(REAL_REPLIES);
        assert!(result.unknown.is_empty(), "unpronounced: {:?}", result.unknown);
        assert!(result.sentences.len() >= 5);
    }

    // The same rules measured against the stock lexicon's own inflections, so a regression
    // in a rule shows up as a lower agreement rate.
    // Run with: TTS_MODEL_DIR=/path/to/kokoro-multi-lang-v1_0 cargo test --lib -- --ignored
    #[test]
    #[ignore]
    fn rules_reproduce_the_stock_lexicons_own_inflections() {
        let dir = std::env::var("TTS_MODEL_DIR").expect("set TTS_MODEL_DIR");
        let path = std::path::PathBuf::from(dir).join("lexicon-us-en.txt");
        let lexicon = Lexicon::load(&[path.as_path()]).unwrap();
        let expected: Vec<(String, String)> = lexicon
            .entries()
            .filter(|(w, _)| w.len() >= 4 && w.chars().all(|c| c.is_ascii_lowercase()))
            .map(|(w, p)| (w.clone(), p.clone()))
            .collect();
        let phonemizer = Phonemizer::new(lexicon);

        let rate = |suffixes: &[&str]| {
            let (mut total, mut exact) = (0, 0);
            for (word, phonemes) in &expected {
                if !suffixes.iter().any(|s| word.ends_with(s)) {
                    continue;
                }
                if let Some(derived) = phonemizer.inflect(word) {
                    total += 1;
                    exact += usize::from(&derived == phonemes);
                }
            }
            (exact as f32 / total as f32, total)
        };

        let (s, s_total) = rate(&["s"]);
        let (ed, ed_total) = rate(&["ed"]);
        let (ing, ing_total) = rate(&["ing"]);
        println!("-s {s:.2} ({s_total}), -ed {ed:.2} ({ed_total}), -ing {ing:.2} ({ing_total})");
        assert!(s >= 0.90, "-s agreement {s:.2}");
        assert!(ed >= 0.85, "-ed agreement {ed:.2}");
        assert!(ing >= 0.55, "-ing agreement {ing:.2}");
    }
}
