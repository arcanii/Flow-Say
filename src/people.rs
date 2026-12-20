//! The people `say` talks to, kept in `people.json` in the app's folder
//! (the design's "People"): each one's name as it's written, how it's said
//! where that differs (a respelling, or IPA between slashes), and a voice
//! and rate of their own, one of them the person at the computer now.
//! Names are the user's own and go nowhere but this file. A name in the
//! text is spoken as it's said ([`People::parts`]), so neither the
//! assistant nor a script needs to know how to say it, by the voices that
//! can read how it's said. `--person`, `--who`, `--people` and `--forget`
//! are here.

use std::cmp::Reverse;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{json, Value};

use crate::args;
use crate::place;
use crate::printed;
use crate::voices::{Blend, Language};

/// The file's format, written in it. A newer one isn't read, so an older
/// `say` never writes over what it doesn't know.
pub const FORMAT: u64 = 1;

/// Someone `say` talks to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Person {
    /// How the name is written.
    pub name: String,
    /// How it sounds where that differs: a respelling (`Meeka`, or `ミカ`
    /// for a Japanese voice), said by the voices whose language reads its
    /// letters, or IPA between slashes (`/mˈiːkə/`), which goes to the
    /// model as phonemes in any voice. Empty for as it's written.
    pub said: String,
    /// One of Kokoro's voices or a blend, empty for the default.
    pub voice: String,
    /// Words a minute, 0 for the default.
    pub rate: f32,
}

impl Person {
    /// How the person is shown: `Mika`, or `Mika (said Meeka)` where it's
    /// said otherwise.
    pub fn shown(&self) -> String {
        if self.said.is_empty() || self.said == self.name {
            self.name.clone()
        } else {
            format!("{} (said {})", self.name, self.said)
        }
    }
}

/// Everyone on the list, and who's at the computer now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct People {
    /// Whether the file was there. The first time's question is asked only
    /// where it isn't, and a question skipped writes it, empty.
    pub kept: bool,
    /// The person now, by name: one for the computer, not one for each tab.
    pub now: Option<String>,
    pub people: Vec<Person>,
}

/// A stretch of text with the names in it put as they're said: words for
/// espeak-ng, or a name's own IPA, which goes to the model as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Words(String),
    Phonemes(String),
}

impl People {
    /// The list at `path`, or nobody where there's no file yet.
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Self::from_json(&bytes).map_err(|why| format!("{}: {why}", path.display()))
    }

    fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let value: Value = serde_json::from_slice(bytes).map_err(|error| format!("not one of say's lists of people ({error})"))?;
        let format = value.get("format").and_then(Value::as_u64).ok_or("not one of say's lists of people (no format)")?;
        if format > FORMAT {
            return Err(format!("written by a newer say (format {format}; this one reads {FORMAT})"));
        }
        let text = |person: &Value, field: &str| person.get(field).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        let mut people = Vec::new();
        for person in value.get("people").and_then(Value::as_array).into_iter().flatten() {
            let name = text(person, "name");
            if name.is_empty() {
                return Err("each person on it needs a name".into());
            }
            let rate = person.get("rate").and_then(Value::as_f64).filter(|rate| rate.is_finite() && *rate > 0.0).unwrap_or(0.0) as f32;
            people.push(Person { name, said: text(person, "said"), voice: text(person, "voice"), rate });
        }
        let mut read = Self { kept: true, now: None, people };
        // A person now who isn't on the list is nobody.
        read.now = value.get("now").and_then(Value::as_str).and_then(|now| read.find(now)).map(|at| read.people[at].name.clone());
        Ok(read)
    }

    /// Writes the list to `path`, whole or not at all: a person a line,
    /// their fields in the design's order, for someone reading it.
    pub fn write(&mut self, path: &Path) -> Result<(), String> {
        let failed = |error: std::io::Error| format!("{}: {error}", path.display());
        let quoted = |text: &str| Value::from(text).to_string();
        let people: Vec<String> = self
            .people
            .iter()
            .map(|person| format!("    {{\"name\": {}, \"said\": {}, \"voice\": {}, \"rate\": {}}}", quoted(&person.name), quoted(&person.said), quoted(&person.voice), number(person.rate)))
            .collect();
        let people = if people.is_empty() { "[]".to_string() } else { format!("[\n{}\n  ]", people.join(",\n")) };
        let now = self.now.as_deref().map_or_else(|| "null".to_string(), quoted);
        let text = format!("{{\n  \"format\": {FORMAT},\n  \"now\": {now},\n  \"people\": {people}\n}}\n");
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let part = path.with_extension("json.part");
        std::fs::write(&part, text).map_err(failed)?;
        std::fs::rename(&part, path).map_err(failed)?;
        self.kept = true;
        Ok(())
    }

    /// The person at the computer now.
    pub fn now(&self) -> Option<&Person> {
        self.now.as_deref().and_then(|now| self.find(now)).map(|at| &self.people[at])
    }

    /// Where `name` is on the list, matched in any case.
    fn find(&self, name: &str) -> Option<usize> {
        let name = name.trim().to_lowercase();
        self.people.iter().position(|person| person.name.to_lowercase() == name)
    }

    /// Makes `name` the person now, added where they're new, with whatever
    /// else is given kept as theirs. Someone on the list keeps their name
    /// as it was first written, whatever its case this time.
    pub fn choose(&mut self, name: &str, said: Option<&str>, voice: Option<&str>, rate: Option<f32>) -> &mut Person {
        let at = match self.find(name) {
            Some(at) => at,
            None => {
                self.people.push(Person { name: name.trim().to_string(), ..Person::default() });
                self.people.len() - 1
            }
        };
        let person = &mut self.people[at];
        if let Some(said) = said {
            person.said = said.trim().to_string();
        }
        if let Some(voice) = voice {
            person.voice = voice.trim().to_string();
        }
        if let Some(rate) = rate {
            person.rate = rate;
        }
        self.now = Some(person.name.clone());
        person
    }

    /// Takes `name` off the list, and whether they were on it. Nobody is
    /// the person now where they were.
    pub fn forget(&mut self, name: &str) -> bool {
        let Some(at) = self.find(name) else { return false };
        let gone = self.people.remove(at);
        if self.now.as_deref().is_some_and(|now| now.to_lowercase() == gone.name.to_lowercase()) {
            self.now = None;
        }
        true
    }

    /// `words` with each name on the list that's said otherwise put as
    /// it's said by a voice speaking `language`: whole words, in any case
    /// (`MIKA`, `Mika's`, never `Mikael`), the longest name first. IPA is
    /// a part of its own, in any language. A respelling takes the name's
    /// place among the words where the language reads its letters
    /// ([`Script::read_in`]); elsewhere the name stays as it's written, so
    /// a respelling in kana never reaches English's espeak-ng, which says
    /// each kana as "Japanese letter".
    pub fn parts(&self, words: &str, language: Language) -> Vec<Part> {
        let mut named: Vec<&Person> = self.people.iter().filter(|person| !person.said.is_empty() && person.said != person.name).collect();
        named.sort_by_key(|person| Reverse(person.name.chars().count()));
        let mut parts = Vec::new();
        let mut plain = String::new();
        let mut at = 0;
        'words: while let Some(next) = words[at..].chars().next() {
            if !words[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
                for person in &named {
                    let Some(length) = matched(&words[at..], &person.name) else { continue };
                    if words[at + length..].chars().next().is_some_and(char::is_alphanumeric) {
                        continue;
                    }
                    match ipa(&person.said) {
                        Some(phonemes) => {
                            if !plain.trim().is_empty() {
                                parts.push(Part::Words(std::mem::take(&mut plain)));
                            }
                            plain.clear();
                            parts.push(Part::Phonemes(phonemes.to_string()));
                        }
                        None if reads(language, &person.said) => plain.push_str(&person.said),
                        None => plain.push_str(&words[at..at + length]),
                    }
                    at += length;
                    continue 'words;
                }
            }
            plain.push(next);
            at += next.len_utf8();
        }
        if !plain.trim().is_empty() {
            parts.push(Part::Words(plain));
        }
        parts
    }
}

/// The bytes of `text` that `name` matches from its start, in any case.
fn matched(text: &str, name: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    for wanted in name.chars() {
        let (_, got) = chars.next()?;
        if !got.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    Some(chars.next().map_or(text.len(), |(at, _)| at))
}

/// The IPA in a `said` given between slashes.
pub fn ipa(said: &str) -> Option<&str> {
    said.trim().strip_prefix('/')?.strip_suffix('/').map(str::trim).filter(|phonemes| !phonemes.is_empty())
}

/// Whether a voice speaking `language` reads `said`, a respelling: every
/// letter in it in a script the language reads. Spaces, marks and digits
/// are anyone's.
fn reads(language: Language, said: &str) -> bool {
    said.chars().filter_map(Script::of).all(|script| script.read_in(language))
}

/// The script a letter is written in, as far as Kokoro's languages read
/// them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Script {
    Latin,
    Devanagari,
    Kana,
    Han,
    /// Greek, Cyrillic, Hangul and the rest.
    Other,
}

impl Script {
    /// `c`'s script, or none where it isn't a letter.
    fn of(c: char) -> Option<Self> {
        if !c.is_alphabetic() {
            return None;
        }
        Some(match c {
            'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}' => Self::Latin,
            '\u{900}'..='\u{97F}' => Self::Devanagari,
            '\u{3041}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => Self::Kana,
            '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' => Self::Han,
            _ => Self::Other,
        })
    }

    /// Whether `language`'s phonemes read it as words. Latin letters are
    /// every language's but Japanese's, which spells them out a letter at
    /// a time (Mandarin's says them in English); Devanagari espeak-ng's,
    /// Hindi's own and the rest's through Hindi, whose data it carries;
    /// kana Japanese's alone; and Han characters Japanese's and
    /// Mandarin's, each reading them its own way. espeak-ng says any
    /// other script by its name, letter by letter (`ミカ` in English is
    /// "Japanese letter, Japanese letter"), or not at all, and Japanese's
    /// and Mandarin's phonemes leave it out.
    fn read_in(self, language: Language) -> bool {
        match self {
            Self::Latin => language != Language::Japanese,
            Self::Devanagari => language.espeak().is_some(),
            Self::Kana => language == Language::Japanese,
            Self::Han => matches!(language, Language::Japanese | Language::Mandarin),
            Self::Other => false,
        }
    }
}

/// A rate as JSON: whole where it's whole, so 0 reads as 0.
fn number(rate: f32) -> Value {
    if rate.fract() == 0.0 {
        json!(rate as i64)
    } else {
        json!(rate)
    }
}

/// `--person`: who's at the computer now, added if they're new, with
/// `--said`, `-v` and `-r` kept as theirs. It speaks nothing.
pub fn person(name: &str, asked: &args::Person) -> ExitCode {
    changed(name, |people| {
        if let Some(voice) = asked.voice.as_deref().filter(|voice| !voice.trim().is_empty()) {
            Blend::read(voice.trim())?;
        }
        people.choose(&asked.name, asked.said.as_deref(), asked.voice.as_deref(), asked.rate);
        Ok(())
    })
}

/// `--forget`: someone taken off the list.
pub fn forget(name: &str, who: &str) -> ExitCode {
    changed(name, |people| if people.forget(who) { Ok(()) } else { Err(format!("{}: not on the list (say --people lists them)", who.trim())) })
}

/// The list read, changed by `change`, and written again.
fn changed(name: &str, change: impl FnOnce(&mut People) -> Result<(), String>) -> ExitCode {
    let done = place::find().and_then(|place| {
        let path = place.people();
        let mut people = People::read(&path)?;
        change(&mut people)?;
        people.write(&path)
    });
    finished(name, done)
}

/// `--who`: the person now. With nobody set, nothing, and exit 1.
pub fn who(name: &str) -> ExitCode {
    match place::find().and_then(|place| People::read(&place.people())) {
        Ok(people) => match people.now() {
            Some(now) => printed(&now.shown()),
            None => ExitCode::FAILURE,
        },
        Err(why) => finished(name, Err(why)),
    }
}

/// `--people`: everyone, a line each, the person now marked with `*`, and
/// their own voice and rate where they have them.
pub fn list(name: &str) -> ExitCode {
    match place::find().and_then(|place| People::read(&place.people())) {
        Ok(people) => printed(&listed(&people)),
        Err(why) => finished(name, Err(why)),
    }
}

/// The lines `--people` prints.
fn listed(people: &People) -> String {
    let now = people.now().map(|now| now.name.as_str());
    let mut lines = Vec::new();
    for person in &people.people {
        let mut line = format!("{} {}", if Some(person.name.as_str()) == now { '*' } else { ' ' }, person.shown());
        if !person.voice.is_empty() {
            line.push_str(&format!(", {}", person.voice));
        }
        if person.rate > 0.0 {
            line.push_str(&format!(", {} words a minute", person.rate));
        }
        lines.push(line);
    }
    lines.join("\n")
}

fn finished(name: &str, done: Result<(), String>) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{name}: {why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("flow-say-people-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&folder).ok();
        folder
    }

    fn mika() -> People {
        let mut people = People::default();
        people.choose("Mika", Some("Meeka"), Some("af_heart:70+af_nicole:30"), None);
        people
    }

    #[test]
    fn nobody_is_on_a_list_not_yet_kept() {
        let people = People::read(&folder("none").join("people.json")).unwrap();
        assert_eq!(people, People::default());
        assert!(!people.kept && people.now().is_none());
    }

    #[test]
    fn a_list_written_reads_back_the_same() {
        let path = folder("again").join("people.json");
        let mut people = mika();
        people.choose("Sam", None, None, Some(200.0));
        people.write(&path).unwrap();
        let read = People::read(&path).unwrap();
        assert_eq!(read, people);
        assert_eq!(read.now().unwrap().name, "Sam");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"format\": 1") && text.contains("\"rate\": 0") && text.contains("\"rate\": 200"), "{text}");
        assert!(text.contains("{\"name\": \"Mika\", \"said\": \"Meeka\", \"voice\": \"af_heart:70+af_nicole:30\", \"rate\": 0}"), "{text}");
        // Nobody, and a name that needs escaping, read back too.
        let mut odd = People::default();
        odd.write(&path).unwrap();
        assert_eq!(People::read(&path).unwrap(), People { kept: true, ..People::default() });
        odd.choose("Zoë \"Z\" O'Neil", Some("/zˈoʊi/"), None, None);
        odd.write(&path).unwrap();
        assert_eq!(People::read(&path).unwrap(), odd);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_that_isnt_a_list_or_is_newer_is_refused() {
        assert!(People::from_json(b"[1, 2]").is_err());
        assert!(People::from_json(b"not json").is_err());
        assert!(People::from_json(br#"{"format": 2, "people": []}"#).unwrap_err().contains("newer"));
        assert!(People::from_json(br#"{"format": 1, "people": [{"said": "x"}]}"#).unwrap_err().contains("name"));
        let read = People::from_json(br#"{"format": 1, "now": "Nobody", "people": [{"name": "Mika"}]}"#).unwrap();
        assert!(read.kept && read.now().is_none());
        assert_eq!(read.people[0], Person { name: "Mika".into(), ..Person::default() });
    }

    #[test]
    fn choosing_someone_adds_them_or_switches_to_them_keeping_whats_given() {
        let mut people = mika();
        people.choose("Sam", Some("Sahm"), None, None);
        assert_eq!(people.now().unwrap().name, "Sam");
        people.choose("mika", None, None, Some(150.0));
        assert_eq!(people.people.len(), 2);
        let now = people.now().unwrap();
        assert_eq!((now.name.as_str(), now.said.as_str(), now.voice.as_str(), now.rate), ("Mika", "Meeka", "af_heart:70+af_nicole:30", 150.0));
    }

    #[test]
    fn forgetting_the_person_now_leaves_nobody_now() {
        let mut people = mika();
        people.choose("Sam", None, None, None);
        assert!(people.forget("SAM"));
        assert!(people.now().is_none());
        assert!(!people.forget("Sam"));
        assert_eq!(people.people.len(), 1);
    }

    #[test]
    fn a_name_is_shown_with_how_its_said_where_that_differs() {
        assert_eq!(mika().now().unwrap().shown(), "Mika (said Meeka)");
        assert_eq!(Person { name: "Sam".into(), said: "Sam".into(), ..Person::default() }.shown(), "Sam");
        let mut people = mika();
        people.choose("Sam", None, None, Some(200.0));
        assert_eq!(listed(&people), "  Mika (said Meeka), af_heart:70+af_nicole:30\n* Sam, 200 words a minute");
    }

    /// Every language Kokoro v1.0 speaks.
    const LANGUAGES: [Language; 9] = [
        Language::AmericanEnglish,
        Language::BritishEnglish,
        Language::Spanish,
        Language::French,
        Language::Hindi,
        Language::Italian,
        Language::Japanese,
        Language::BrazilianPortuguese,
        Language::Mandarin,
    ];

    /// Mika, said as `said`.
    fn said(said: &str) -> People {
        let mut people = People::default();
        people.choose("Mika", Some(said), None, None);
        people
    }

    /// The languages in which `people` put Mika as `said` among the words.
    fn reading(people: &People, said: &str) -> Vec<Language> {
        LANGUAGES.into_iter().filter(|language| people.parts("Thanks, Mika.", *language) == [Part::Words(format!("Thanks, {said}."))]).collect()
    }

    #[test]
    fn a_name_in_the_text_is_put_as_its_said_in_whole_words_in_any_case() {
        let (people, english) = (mika(), Language::AmericanEnglish);
        assert_eq!(people.parts("Thanks, MIKA. Mika's turn, not Mikael's.", english), [Part::Words("Thanks, Meeka. Meeka's turn, not Mikael's.".into())]);
        assert_eq!(people.parts("Mika", english), [Part::Words("Meeka".into())]);
        assert_eq!(People::default().parts("Mika", english), [Part::Words("Mika".into())]);
        assert!(people.parts(" ", english).is_empty());
    }

    #[test]
    fn a_name_said_in_ipa_is_a_part_of_its_own_and_the_longest_name_wins() {
        let mut people = People::default();
        people.choose("Ann", Some("/ˈæn/"), None, None);
        people.choose("Mary Ann", Some("/mˈɛɹi ˈæn/"), None, None);
        assert_eq!(people.parts("Hello, Mary Ann and Ann.", Language::AmericanEnglish), [Part::Words("Hello, ".into()), Part::Phonemes("mˈɛɹi ˈæn".into()), Part::Words(" and ".into()), Part::Phonemes("ˈæn".into()), Part::Words(".".into())]);
        assert_eq!(ipa(" /mˈiːkə/ "), Some("mˈiːkə"));
        assert_eq!(ipa("Meeka"), None);
        assert_eq!(ipa("//"), None);
    }

    #[test]
    fn a_name_said_in_ipa_is_said_so_in_every_language() {
        let people = said("/mˈiːkə/");
        for language in LANGUAGES {
            assert_eq!(people.parts("Thanks, Mika.", language), [Part::Words("Thanks, ".into()), Part::Phonemes("mˈiːkə".into()), Part::Words(".".into())], "{language:?}");
        }
    }

    #[test]
    fn a_respelling_in_latin_letters_is_said_in_every_language_but_japanese() {
        let people = mika();
        assert_eq!(reading(&people, "Meeka"), LANGUAGES.into_iter().filter(|language| *language != Language::Japanese).collect::<Vec<_>>());
        // Japanese would spell either out a letter at a time, so it spells
        // the name as it's written.
        assert_eq!(people.parts("Thanks, Mika.", Language::Japanese), [Part::Words("Thanks, Mika.".into())]);
        assert_eq!(reading(&said("Méeka"), "Méeka").len(), 8);
    }

    #[test]
    fn a_respelling_in_kana_is_said_by_a_japanese_voice_and_the_others_say_the_name_as_its_written() {
        let people = said("ミカ");
        assert_eq!(reading(&people, "ミカ"), [Language::Japanese]);
        assert_eq!(people.parts("Thanks, Mika. MIKA's here.", Language::AmericanEnglish), [Part::Words("Thanks, Mika. MIKA's here.".into())]);
        assert_eq!(people.parts("Thanks, Mika.", Language::Mandarin), [Part::Words("Thanks, Mika.".into())]);
        assert_eq!(reading(&said("みか"), "みか"), [Language::Japanese]);
    }

    #[test]
    fn a_respelling_is_said_only_in_a_language_that_reads_every_letter_of_it() {
        // Han characters are Japanese's and Mandarin's; Devanagari espeak-ng
        // reads in each of its languages, through Hindi's data.
        assert_eq!(reading(&said("美香"), "美香"), [Language::Japanese, Language::Mandarin]);
        assert_eq!(reading(&said("मीका"), "मीका"), [Language::AmericanEnglish, Language::BritishEnglish, Language::Spanish, Language::French, Language::Hindi, Language::Italian, Language::BrazilianPortuguese]);
        // Nobody reads Cyrillic, nor kana among Latin letters.
        assert!(reading(&said("Мика"), "Мика").is_empty());
        assert!(reading(&said("Mika-ちゃん"), "Mika-ちゃん").is_empty());
        // Spaces, marks and digits are anyone's.
        assert_eq!(reading(&said("Mee-ka 2"), "Mee-ka 2").len(), 8);
        assert_eq!(reading(&said("ミカ・2"), "ミカ・2"), [Language::Japanese]);
    }

    #[test]
    fn a_longer_name_whose_respelling_isnt_read_still_wins_over_a_shorter_one() {
        let mut people = mika();
        people.choose("Mika Tanaka", Some("ミカ・タナカ"), None, None);
        assert_eq!(people.parts("Mika Tanaka and Mika.", Language::AmericanEnglish), [Part::Words("Mika Tanaka and Meeka.".into())]);
        assert_eq!(people.parts("Mika Tanaka and Mika.", Language::Japanese), [Part::Words("ミカ・タナカ and Mika.".into())]);
    }
}
