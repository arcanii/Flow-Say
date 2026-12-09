//! Words and their parts of speech as Python jieba 0.42.1's `posseg.lcut`
//! finds them, which misaki's v1.1 Mandarin is cut by (flow-say-zh, the
//! design's "Packs"). jieba-rs's own `tag` cuts what its dictionary
//! doesn't know with its plain model and then guesses a tag, where Python's
//! posseg cuts it with its model of words' parts of speech, so the two
//! differ on about a sentence in six; this is posseg's way, written from
//! its code (fxsjy/jieba, MIT). The dictionary's best route is still
//! jieba-rs's (`Jieba::tag` without its model, which also gives each
//! dictionary word's tag), and posseg's model is read from the pack
//! (`share/jieba_posseg.txt`, written from jieba's own tables).

use std::collections::HashMap;

use jieba_rs::Jieba;

/// What Python's viterbi gives a character missing from a state's
/// emissions.
const MIN_FLOAT: f64 = -3.14e100;

/// posseg's model: its states (a place in a word, B, M, E or S, and a
/// part of speech), how likely each starts a run, follows another, and
/// shows each character, and the states each character may take.
pub struct Posseg {
    /// Each state's name, `Bnr`; sorted, so comparing two states' places
    /// compares them as Python compares its tuples, `('B', 'nr')`.
    states: Vec<String>,
    start: Vec<f64>,
    /// `trans[from * n + to]`, minus infinity where Python has none.
    trans: Vec<f64>,
    /// The states each state may go on to, and so whether it may go on.
    next: Vec<Vec<u16>>,
    emit: HashMap<(u16, char), f64>,
    chars: HashMap<char, Vec<u16>>,
}

/// A word and its part of speech.
pub type Tagged = (String, String);

impl Posseg {
    /// The model as `jieba_posseg.txt` writes it: `start <state> <log p>`,
    /// `trans <from> [<to> <log p>]`, `emit <state> <char> <log p>` and
    /// `chars <char> <state>…`, a state's lines after its `start`.
    pub fn read(text: &str) -> Result<Self, String> {
        let bad = |line: &str| format!("jieba's model for parts of speech: can't read {line:?}");
        let mut states: Vec<String> = Vec::new();
        let mut start = Vec::new();
        let mut index: HashMap<String, u16> = HashMap::new();
        let mut links = Vec::new();
        let mut emissions = Vec::new();
        let mut each = Vec::new();
        for line in text.lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
            let fields: Vec<&str> = line.split(' ').collect();
            let float = |field: &str| field.parse::<f64>().map_err(|_| bad(line));
            match fields.as_slice() {
                ["start", state, p] => {
                    index.insert(state.to_string(), states.len() as u16);
                    states.push(state.to_string());
                    start.push(float(p)?);
                }
                ["trans", from] => links.push((from.to_string(), None)),
                ["trans", from, to, p] => links.push((from.to_string(), Some((to.to_string(), float(p)?)))),
                ["emit", state, c, p] => emissions.push((state.to_string(), one_char(c).ok_or_else(|| bad(line))?, float(p)?)),
                ["chars", c, rest @ ..] => each.push((one_char(c).ok_or_else(|| bad(line))?, rest.iter().map(|state| state.to_string()).collect::<Vec<_>>())),
                _ => return Err(bad(line)),
            }
        }
        if states.windows(2).any(|pair| pair[0] >= pair[1]) || states.is_empty() {
            return Err("jieba's model for parts of speech: its states aren't sorted".to_string());
        }
        let n = states.len();
        let find = |state: &str| index.get(state).copied().ok_or_else(|| format!("jieba's model for parts of speech: no state {state}"));
        let mut trans = vec![f64::NEG_INFINITY; n * n];
        let mut next = vec![Vec::new(); n];
        for (from, link) in links {
            let from = find(&from)?;
            if let Some((to, p)) = link {
                let to = find(&to)?;
                trans[from as usize * n + to as usize] = p;
                next[from as usize].push(to);
            }
        }
        let mut emit = HashMap::with_capacity(emissions.len());
        for (state, c, p) in emissions {
            emit.insert((find(&state)?, c), p);
        }
        let mut chars = HashMap::with_capacity(each.len());
        for (c, its) in each {
            chars.insert(c, its.iter().map(|state| find(state)).collect::<Result<Vec<_>, _>>()?);
        }
        Ok(Self { states, start, trans, next, emit, chars })
    }

    /// `sentence`'s words with their parts of speech, as
    /// `jieba.posseg.lcut(sentence)` gives them, the dictionary's from
    /// `jieba`.
    pub fn cut(&self, jieba: &Jieba, sentence: &str) -> Vec<Tagged> {
        let mut words = Vec::new();
        for (inside, block) in blocks(sentence) {
            if inside {
                self.cut_block(jieba, block, &mut words);
                continue;
            }
            // Anything else a word of its own, whitespace or not, as
            // posseg's `re_skip_internal` leaves it, \r\n together.
            let mut rest = block;
            while let Some(c) = rest.chars().next() {
                let length = if rest.starts_with("\r\n") { 2 } else { c.len_utf8() };
                words.push((rest[..length].to_string(), "x".to_string()));
                rest = &rest[length..];
            }
        }
        words
    }

    /// posseg's `__cut_DAG`: the dictionary's best route through `block`,
    /// its single characters gathered and, where together they aren't a
    /// word of the dictionary, cut by the model.
    fn cut_block(&self, jieba: &Jieba, block: &str, words: &mut Vec<Tagged>) {
        let mut gathered = String::new();
        for tag in jieba.tag(block, false) {
            // Without its model, jieba-rs joins a run of single letters and
            // digits into one, as Python's route leaves them one by one.
            let single = tag.word.chars().nth(1).is_none() || (tag.word.chars().all(|c| c.is_ascii_alphanumeric()) && !jieba.has_word(tag.word));
            if single {
                gathered.push_str(tag.word);
                continue;
            }
            self.flush(jieba, &mut gathered, words);
            words.push((tag.word.to_string(), tag.tag.to_string()));
        }
        self.flush(jieba, &mut gathered, words);
    }

    /// The single characters gathered: one alone by the dictionary's tag,
    /// a run the dictionary has each by its own, and any other run cut by
    /// the model.
    fn flush(&self, jieba: &Jieba, gathered: &mut String, words: &mut Vec<Tagged>) {
        if gathered.is_empty() {
            return;
        }
        if gathered.chars().nth(1).is_none() {
            words.push((gathered.clone(), dictionary_tag(jieba, gathered)));
        } else if !jieba.has_word(gathered) {
            self.cut_detail(gathered, words);
        } else {
            for c in gathered.chars() {
                let c = c.to_string();
                let tag = dictionary_tag(jieba, &c);
                words.push((c, tag));
            }
        }
        gathered.clear();
    }

    /// posseg's `__cut_detail`: Han runs by the model; numbers (digits and
    /// dots) `m`, runs of letters and digits from a letter `eng`, and what's
    /// between them `x`.
    fn cut_detail(&self, text: &str, words: &mut Vec<Tagged>) {
        for (han, run) in split_by(text, is_detail_han) {
            if han {
                self.cut_han(run, words);
                continue;
            }
            let chars: Vec<char> = run.chars().collect();
            let mut at = 0;
            let mut other = String::new();
            while at < chars.len() {
                let numeric = |c: char| c == '.' || c.is_ascii_digit();
                let (kind, inside): (&str, fn(char) -> bool) = if numeric(chars[at]) {
                    ("m", |c| c == '.' || c.is_ascii_digit())
                } else if chars[at].is_ascii_alphanumeric() {
                    ("eng", |c| c.is_ascii_alphanumeric())
                } else {
                    other.push(chars[at]);
                    at += 1;
                    continue;
                };
                if !other.is_empty() {
                    words.push((std::mem::take(&mut other), "x".to_string()));
                }
                let from = at;
                while at < chars.len() && inside(chars[at]) {
                    at += 1;
                }
                words.push((chars[from..at].iter().collect(), kind.to_string()));
            }
            if !other.is_empty() {
                words.push((other, "x".to_string()));
            }
        }
    }

    /// posseg's `__cut`: a run of Han characters cut where the model's
    /// likeliest states end words, each word tagged by its last state.
    fn cut_han(&self, run: &str, words: &mut Vec<Tagged>) {
        let chars: Vec<char> = run.chars().collect();
        let path = self.viterbi(&chars);
        let (mut begin, mut next) = (0, 0);
        for (at, &state) in path.iter().enumerate() {
            let (place, tag) = self.states[state as usize].split_at(1);
            match place {
                "B" => begin = at,
                "E" => {
                    words.push((chars[begin..=at].iter().collect(), tag.to_string()));
                    next = at + 1;
                }
                "S" => {
                    words.push((chars[at].to_string(), tag.to_string()));
                    next = at + 1;
                }
                _ => {}
            }
        }
        if next < chars.len() {
            words.push((chars[next..].iter().collect(), self.states[path[next] as usize][1..].to_string()));
        }
    }

    /// The likeliest states for `chars`, as posseg's `viterbi` finds them:
    /// each character's own states where the one before may go on to them
    /// (else any it may go on to, else any), and a tie to the state that
    /// sorts last, as Python's `max` of tuples breaks it.
    fn viterbi(&self, chars: &[char]) -> Vec<u16> {
        let n = self.states.len();
        let all: Vec<u16> = (0..n as u16).collect();
        let emit = |state: u16, c: char| self.emit.get(&(state, c)).copied().unwrap_or(MIN_FLOAT);
        let mut probability: Vec<Option<f64>> = vec![None; n];
        let mut came_from: Vec<Vec<u16>> = Vec::with_capacity(chars.len());
        for &state in self.chars.get(&chars[0]).unwrap_or(&all) {
            probability[state as usize] = Some(self.start[state as usize] + emit(state, chars[0]));
        }
        came_from.push(vec![u16::MAX; n]);
        for &c in &chars[1..] {
            let before: Vec<u16> = (0..n as u16).filter(|&state| probability[state as usize].is_some() && !self.next[state as usize].is_empty()).collect();
            let mut expected = vec![false; n];
            for &state in &before {
                for &to in &self.next[state as usize] {
                    expected[to as usize] = true;
                }
            }
            let mut these: Vec<u16> = self.chars.get(&c).unwrap_or(&all).iter().copied().filter(|&state| expected[state as usize]).collect();
            if these.is_empty() {
                these = if expected.iter().any(|&e| e) { (0..n as u16).filter(|&state| expected[state as usize]).collect() } else { all.clone() };
            }
            let mut now: Vec<Option<f64>> = vec![None; n];
            let mut from = vec![u16::MAX; n];
            for &state in &these {
                // Python's max of (probability, state): the larger, or of
                // equal ones the state that sorts last, which is the last.
                let mut best: Option<(f64, u16)> = None;
                for &earlier in &before {
                    let p = probability[earlier as usize].unwrap_or(f64::NEG_INFINITY) + self.trans[earlier as usize * n + state as usize] + emit(state, c);
                    if best.is_none_or(|(most, _)| p >= most) {
                        best = Some((p, earlier));
                    }
                }
                // With nothing before that may go on, Python's max has
                // nothing to choose from; the state starts afresh here.
                let (p, earlier) = best.unwrap_or((self.start[state as usize] + emit(state, c), u16::MAX));
                now[state as usize] = Some(p);
                from[state as usize] = earlier;
            }
            probability = now;
            came_from.push(from);
        }
        let mut last: Option<(f64, u16)> = None;
        for state in 0..n as u16 {
            if let Some(p) = probability[state as usize] {
                if last.is_none_or(|(most, _)| p >= most) {
                    last = Some((p, state));
                }
            }
        }
        let mut state = last.map_or(0, |(_, state)| state);
        let mut path = vec![0; chars.len()];
        for at in (0..chars.len()).rev() {
            path[at] = state;
            let back = came_from[at][state as usize];
            if back != u16::MAX {
                state = back;
            }
        }
        path
    }
}

/// A word's tag in jieba's dictionary, or `x` where it has none.
fn dictionary_tag(jieba: &Jieba, word: &str) -> String {
    if !jieba.has_word(word) {
        return "x".to_string();
    }
    jieba.tag(word, false).first().map_or("x", |tag| tag.tag).to_string()
}

/// The only character of `text`, if it has one and no more.
fn one_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// posseg's `re_han_internal`: Han characters to U+9FD5, letters, digits
/// and `+#&._`.
fn is_internal(c: char) -> bool {
    is_detail_han(c) || c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '&' | '.' | '_')
}

/// posseg's `re_han_detail`: Han characters to U+9FD5, where jieba 0.42.1's
/// patterns end.
fn is_detail_han(c: char) -> bool {
    ('\u{4E00}'..='\u{9FD5}').contains(&c)
}

/// `sentence` cut into what posseg cuts with the dictionary and what it
/// takes a character at a time.
fn blocks(sentence: &str) -> Vec<(bool, &str)> {
    split_by(sentence, is_internal)
}

/// `text` cut into runs of what `kind` says yes to, and of what it says no
/// to, in order.
fn split_by(text: &str, kind: impl Fn(char) -> bool) -> Vec<(bool, &str)> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut current = None;
    for (at, c) in text.char_indices() {
        let this = kind(c);
        if current.is_some_and(|current| current != this) {
            runs.push((current.unwrap_or(false), &text[start..at]));
            start = at;
        }
        current = Some(this);
    }
    if let Some(current) = current {
        runs.push((current, &text[start..]));
    }
    runs
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::OnceLock;

    /// The pack's model, where the source has it.
    pub(crate) fn model() -> &'static Posseg {
        static MODEL: OnceLock<Posseg> = OnceLock::new();
        MODEL.get_or_init(|| Posseg::read(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../packs/flow-say-zh/share/jieba_posseg.txt")).unwrap()).unwrap())
    }

    pub(crate) fn jieba() -> &'static Jieba {
        static JIEBA: OnceLock<Jieba> = OnceLock::new();
        JIEBA.get_or_init(Jieba::new)
    }

    fn cut(sentence: &str) -> String {
        model().cut(jieba(), sentence).iter().map(|(word, tag)| format!("{word}/{tag}")).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_the_dictionary_doesnt_join_is_cut_by_the_model_of_parts_of_speech() {
        // Each as Python jieba 0.42.1's posseg.lcut gives it, where
        // jieba-rs's tag gives 很/zg 好/a, 很难/a and 事忘得/ud.
        assert_eq!(cut("这是一个很好的App。"), "这/r 是/v 一个/m 很好/a 的/uj App/eng 。/x");
        assert_eq!(cut("这个问题很难回答"), "这个/r 问题/n 很/d 难/a 回答/v");
        assert_eq!(cut("我把这件事忘得一干二净。"), "我/r 把/p 这件/mq 事/n 忘/v 得/ud 一干二净/l 。/x");
        assert_eq!(cut("我用Flow写代码"), "我/r 用/p Flow/eng 写/v 代码/n");
    }

    #[test]
    fn a_dictionary_word_keeps_its_tag_and_anything_else_is_x() {
        assert_eq!(cut("我是中国人"), "我/r 是/v 中国/ns 人/n");
        assert_eq!(cut("好, 吗"), "好/a ,/x  /x 吗/y");
    }
}
