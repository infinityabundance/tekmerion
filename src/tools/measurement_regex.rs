//! Minimal Python-compatible regular-expression engine for the measurement
//! tooling ports (T11.131.3).
//!
//! Supports the subset used by the measurement tools: literals, `.`, character
//! classes/ranges, `\d \s \w \D \S \W`, anchors `^ $ \A \Z \b`, capturing and
//! non-capturing groups, alternation, `* + ? {m} {m,} {m,n}` with optional
//! non-greedy `?`, positive lookahead `(?=...)`, and leading/mid-pattern inline
//! flags `(?i)`, `(?m)`, `(?s)`. **Not on the verdict path.**

#[derive(Debug, Clone)]
pub struct RegexOptions {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dotall: bool,
}

impl Default for RegexOptions {
    fn default() -> Self {
        RegexOptions {
            ignore_case: false,
            multiline: false,
            dotall: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RegexMatch {
    pub start: usize,
    pub end: usize,
    /// Group 0 is the full match; entries may be None for optional groups.
    pub groups: Vec<Option<(usize, usize)>>,
}

impl RegexMatch {
    pub fn group<'a>(&self, text: &'a str, index: usize) -> Option<&'a str> {
        self.groups
            .get(index)
            .and_then(|group| *group)
            .map(|(start, end)| &text[start..end])
    }
}

#[derive(Debug, Clone)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Digit,
    Space,
    Word,
    NotDigit,
    NotSpace,
    NotWord,
}

#[derive(Debug, Clone)]
struct CharClass {
    negated: bool,
    items: Vec<ClassItem>,
}

impl CharClass {
    fn matches(&self, ch: char) -> bool {
        let raw = self.items.iter().any(|item| match item {
            ClassItem::Char(c) => *c == ch,
            ClassItem::Range(a, b) => ch >= *a && ch <= *b,
            ClassItem::Digit => ch.is_ascii_digit(),
            ClassItem::Space => ch.is_whitespace(),
            ClassItem::Word => ch.is_alphanumeric() || ch == '_',
            ClassItem::NotDigit => !ch.is_ascii_digit(),
            ClassItem::NotSpace => !ch.is_whitespace(),
            ClassItem::NotWord => !(ch.is_alphanumeric() || ch == '_'),
        });
        if self.negated {
            !raw
        } else {
            raw
        }
    }
}

#[derive(Debug, Clone)]
enum Node {
    Empty,
    Char(char),
    Any,
    Class(CharClass),
    Digit,
    Space,
    Word,
    NotDigit,
    NotSpace,
    NotWord,
    Start,
    BackslashA,
    End,
    BackslashZ,
    WordBoundary,
    Group {
        index: Option<usize>,
        body: Box<Node>,
    },
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        body: Box<Node>,
        min: usize,
        max: Option<usize>,
        greedy: bool,
    },
    Lookahead(Box<Node>),
}

#[derive(Debug, Clone)]
pub struct Regex {
    node: Node,
    options: RegexOptions,
    group_count: usize,
}

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    options: RegexOptions,
    group_count: usize,
    _text: &'a str,
}

impl<'a> Parser<'a> {
    fn new(pattern: &'a str) -> Self {
        Parser {
            chars: pattern.chars().collect(),
            pos: 0,
            options: RegexOptions::default(),
            group_count: 0,
            _text: pattern,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn parse_alt(&mut self) -> Result<Node, String> {
        let mut branches = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.parse_concat()?);
        }
        if branches.len() == 1 {
            Ok(branches.remove(0))
        } else {
            Ok(Node::Alt(branches))
        }
    }

    fn parse_concat(&mut self) -> Result<Node, String> {
        let mut items: Vec<Node> = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == ')' || ch == '|' {
                break;
            }
            if ch == '(' {
                // Handle inline flags and lookahead.
                if self.chars.get(self.pos + 1) == Some(&'?') {
                    let rest: String = self.chars[self.pos..].iter().collect();
                    if rest.starts_with("(?:") {
                        self.pos += 3;
                        let body = self.parse_alt()?;
                        self.expect(')')?;
                        let body = self.parse_quantifier(body)?;
                        items.push(body);
                        continue;
                    }
                    if rest.starts_with("(?=") {
                        self.pos += 3;
                        let body = self.parse_alt()?;
                        self.expect(')')?;
                        let body = self.parse_quantifier(Node::Lookahead(Box::new(body)))?;
                        items.push(body);
                        continue;
                    }
                    if rest.starts_with("(?") {
                        // Inline flag group like (?i), (?im), (?s)
                        self.pos += 2;
                        let mut flags = String::new();
                        while let Some(c) = self.peek() {
                            if c == ')' {
                                self.pos += 1;
                                break;
                            }
                            flags.push(c);
                            self.pos += 1;
                        }
                        for flag in flags.chars() {
                            match flag {
                                'i' => self.options.ignore_case = true,
                                'm' => self.options.multiline = true,
                                's' => self.options.dotall = true,
                                _ => {}
                            }
                        }
                        continue;
                    }
                }
                self.pos += 1;
                self.group_count += 1;
                let index = self.group_count;
                let body = self.parse_alt()?;
                self.expect(')')?;
                let group = Node::Group {
                    index: Some(index),
                    body: Box::new(body),
                };
                let group = self.parse_quantifier(group)?;
                items.push(group);
                continue;
            }
            if ch == '[' {
                let class = self.parse_class()?;
                let class = self.parse_quantifier(class)?;
                items.push(class);
                continue;
            }
            let atom = self.parse_atom()?;
            let atom = self.parse_quantifier(atom)?;
            items.push(atom);
        }
        if items.is_empty() {
            Ok(Node::Empty)
        } else if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(Node::Concat(items))
        }
    }

    fn expect(&mut self, want: char) -> Result<(), String> {
        match self.next() {
            Some(c) if c == want => Ok(()),
            other => Err(format!("regex: expected '{want}', got {other:?}")),
        }
    }

    fn parse_atom(&mut self) -> Result<Node, String> {
        let Some(ch) = self.next() else {
            return Ok(Node::Empty);
        };
        Ok(match ch {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => {
                let esc = self
                    .next()
                    .ok_or_else(|| "regex: trailing backslash".to_string())?;
                match esc {
                    'd' => Node::Digit,
                    's' => Node::Space,
                    'w' => Node::Word,
                    'D' => Node::NotDigit,
                    'S' => Node::NotSpace,
                    'W' => Node::NotWord,
                    'A' => Node::BackslashA,
                    'Z' => Node::BackslashZ,
                    'b' => Node::WordBoundary,
                    'n' => Node::Char('\n'),
                    'r' => Node::Char('\r'),
                    't' => Node::Char('\t'),
                    other => Node::Char(other),
                }
            }
            other => Node::Char(other),
        })
    }

    fn parse_quantifier(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0usize, None)
            }
            Some('+') => {
                self.pos += 1;
                (1usize, None)
            }
            Some('?') => {
                self.pos += 1;
                (0usize, Some(1usize))
            }
            Some('{') => {
                let save = self.pos;
                self.pos += 1;
                let digits_start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
                if self.pos == digits_start {
                    self.pos = save;
                    return Ok(atom);
                }
                let first: usize = self.chars[digits_start..self.pos]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0);
                if self.peek() == Some('}') {
                    self.pos += 1;
                    (first, Some(first))
                } else if self.peek() == Some(',') {
                    self.pos += 1;
                    let second_start = self.pos;
                    while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                        self.pos += 1;
                    }
                    let max = if self.pos == second_start {
                        None
                    } else {
                        Some(
                            self.chars[second_start..self.pos]
                                .iter()
                                .collect::<String>()
                                .parse()
                                .unwrap_or(0),
                        )
                    };
                    if self.peek() == Some('}') {
                        self.pos += 1;
                        (first, max)
                    } else {
                        self.pos = save;
                        return Ok(atom);
                    }
                } else {
                    self.pos = save;
                    return Ok(atom);
                }
            }
            _ => return Ok(atom),
        };
        let greedy = if self.peek() == Some('?') {
            self.pos += 1;
            false
        } else {
            true
        };
        Ok(Node::Repeat {
            body: Box::new(atom),
            min,
            max,
            greedy,
        })
    }

    fn parse_class(&mut self) -> Result<Node, String> {
        self.expect('[')?;
        let mut negated = false;
        if self.peek() == Some('^') {
            negated = true;
            self.pos += 1;
        }
        let mut items: Vec<ClassItem> = Vec::new();
        let mut first = true;
        while let Some(ch) = self.peek() {
            if ch == ']' && !first {
                self.pos += 1;
                return Ok(Node::Class(CharClass { negated, items }));
            }
            first = false;
            self.pos += 1;
            let item_char = if ch == '\\' {
                match self.next() {
                    Some('d') => {
                        items.push(ClassItem::Digit);
                        continue;
                    }
                    Some('s') => {
                        items.push(ClassItem::Space);
                        continue;
                    }
                    Some('w') => {
                        items.push(ClassItem::Word);
                        continue;
                    }
                    Some('D') => {
                        items.push(ClassItem::NotDigit);
                        continue;
                    }
                    Some('S') => {
                        items.push(ClassItem::NotSpace);
                        continue;
                    }
                    Some('W') => {
                        items.push(ClassItem::NotWord);
                        continue;
                    }
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    Some(other) => other,
                    None => return Err("regex: unterminated class escape".to_string()),
                }
            } else {
                ch
            };
            if self.peek() == Some('-')
                && self.chars.get(self.pos + 1).copied() != Some(']')
                && self.chars.get(self.pos + 1).is_some()
            {
                self.pos += 1;
                let end_ch = match self.next() {
                    Some('\\') => self.next().unwrap_or('\\'),
                    Some(c) => c,
                    None => return Err("regex: unterminated class range".to_string()),
                };
                items.push(ClassItem::Range(item_char, end_ch));
            } else {
                items.push(ClassItem::Char(item_char));
            }
        }
        Err("regex: unterminated character class".to_string())
    }
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, String> {
        Regex::new_with(pattern, RegexOptions::default())
    }

    pub fn new_with(pattern: &str, options: RegexOptions) -> Result<Regex, String> {
        let mut parser = Parser::new(pattern);
        parser.options = options;
        let node = parser.parse_alt()?;
        if parser.pos != parser.chars.len() {
            return Err(format!("regex: unexpected input at {}", parser.pos));
        }
        Ok(Regex {
            node,
            options: parser.options,
            group_count: parser.group_count,
        })
    }

    pub fn find(&self, text: &str) -> Option<RegexMatch> {
        self.find_from(text, 0)
    }

    pub fn find_from(&self, text: &str, from: usize) -> Option<RegexMatch> {
        let mut pos = from.min(text.len());
        loop {
            if let Some(found) = self.match_at(text, pos) {
                return Some(found);
            }
            if pos >= text.len() {
                return None;
            }
            let ch = text[pos..].chars().next().unwrap();
            pos += ch.len_utf8();
        }
    }

    pub fn match_at(&self, text: &str, pos: usize) -> Option<RegexMatch> {
        let mut caps: Vec<Option<(usize, usize)>> = vec![None; self.group_count + 1];
        let mut result = None;
        let started = pos;
        let ok = self.match_node(&self.node, text, pos, &mut caps, &mut |end, c| {
            c[0] = Some((started, end));
            result = Some(RegexMatch {
                start: started,
                end,
                groups: c.clone(),
            });
            true
        });
        if ok {
            result
        } else {
            None
        }
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    pub fn match_anchored(&self, text: &str) -> Option<RegexMatch> {
        // Python re.match anchors at position 0 but respects ^/multiline as usual.
        self.match_at(text, 0)
    }

    pub fn full_match(&self, text: &str) -> Option<RegexMatch> {
        let found = self.match_at(text, 0)?;
        if found.end == text.len() {
            Some(found)
        } else {
            None
        }
    }

    pub fn find_iter<'a>(&'a self, text: &'a str) -> Vec<RegexMatch> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        while pos <= text.len() {
            let Some(found) = self.find_from(text, pos) else {
                break;
            };
            let next = if found.end == found.start {
                found.end
                    + text[found.end..]
                        .chars()
                        .next()
                        .map(|c| c.len_utf8())
                        .unwrap_or(1)
            } else {
                found.end
            };
            let empty_at_end = found.start == found.end && found.end == text.len();
            out.push(found);
            if empty_at_end || next > text.len() {
                break;
            }
            pos = next;
        }
        out
    }

    pub fn split(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        while pos <= text.len() {
            let Some(found) = self.find_from(text, pos) else {
                break;
            };
            out.push(text[last..found.start].to_string());
            last = found.end;
            if found.end == found.start {
                if found.end >= text.len() {
                    break;
                }
                let ch = text[found.end..].chars().next().unwrap();
                pos = found.end + ch.len_utf8();
            } else {
                pos = found.end;
            }
        }
        out.push(text[last..].to_string());
        out
    }

    pub fn sub(&self, text: &str, replacement: &str) -> String {
        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        while pos <= text.len() {
            let Some(found) = self.find_from(text, pos) else {
                break;
            };
            out.push_str(&text[last..found.start]);
            out.push_str(replacement);
            last = found.end;
            if found.end == found.start {
                if found.end >= text.len() {
                    break;
                }
                let ch = text[found.end..].chars().next().unwrap();
                out.push(ch);
                last = found.end + ch.len_utf8();
                pos = last;
            } else {
                pos = found.end;
            }
        }
        out.push_str(&text[last..]);
        out
    }

    fn char_eq(&self, a: char, b: char) -> bool {
        if self.options.ignore_case {
            a.to_lowercase().eq(b.to_lowercase())
        } else {
            a == b
        }
    }

    fn match_node(
        &self,
        node: &Node,
        text: &str,
        pos: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(usize, &mut Vec<Option<(usize, usize)>>) -> bool,
    ) -> bool {
        match node {
            Node::Empty => k(pos, caps),
            Node::Char(expected) => match text[pos..].chars().next() {
                Some(ch) if self.char_eq(ch, *expected) => k(pos + ch.len_utf8(), caps),
                _ => false,
            },
            Node::Any => match text[pos..].chars().next() {
                Some(ch) if self.options.dotall || ch != '\n' => k(pos + ch.len_utf8(), caps),
                _ => false,
            },
            Node::Class(class) => match text[pos..].chars().next() {
                Some(ch) => {
                    let matched = if self.options.ignore_case {
                        if class.negated {
                            !class.matches(ch)
                                && !class.matches(ch.to_ascii_lowercase())
                                && !class.matches(ch.to_ascii_uppercase())
                        } else {
                            class.matches(ch)
                                || class.matches(ch.to_ascii_lowercase())
                                || class.matches(ch.to_ascii_uppercase())
                        }
                    } else {
                        class.matches(ch)
                    };
                    if matched {
                        k(pos + ch.len_utf8(), caps)
                    } else {
                        false
                    }
                }
                None => false,
            },
            Node::Digit
            | Node::Space
            | Node::Word
            | Node::NotDigit
            | Node::NotSpace
            | Node::NotWord => match text[pos..].chars().next() {
                Some(ch) => {
                    let item = match node {
                        Node::Digit => ClassItem::Digit,
                        Node::Space => ClassItem::Space,
                        Node::Word => ClassItem::Word,
                        Node::NotDigit => ClassItem::NotDigit,
                        Node::NotSpace => ClassItem::NotSpace,
                        _ => ClassItem::NotWord,
                    };
                    let class = CharClass {
                        negated: false,
                        items: vec![item],
                    };
                    if class.matches(ch) {
                        k(pos + ch.len_utf8(), caps)
                    } else {
                        false
                    }
                }
                None => false,
            },
            Node::Start => {
                let at_start =
                    pos == 0 || (self.options.multiline && pos > 0 && text[..pos].ends_with('\n'));
                if at_start {
                    k(pos, caps)
                } else {
                    false
                }
            }
            Node::BackslashA => {
                if pos == 0 {
                    k(pos, caps)
                } else {
                    false
                }
            }
            Node::End => {
                let at_end = pos == text.len()
                    || (pos + 1 == text.len() && text[pos..].starts_with('\n'))
                    || (self.options.multiline && text[pos..].starts_with('\n'));
                if at_end {
                    k(pos, caps)
                } else {
                    false
                }
            }
            Node::BackslashZ => {
                if pos == text.len() {
                    k(pos, caps)
                } else {
                    false
                }
            }
            Node::WordBoundary => {
                let is_word =
                    |ch: Option<char>| ch.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false);
                let before = text[..pos].chars().last();
                let after = text[pos..].chars().next();
                let boundary = is_word(before) != is_word(after);
                if boundary {
                    k(pos, caps)
                } else {
                    false
                }
            }
            Node::Group { index, body } => {
                let Some(slot) = index else {
                    return self.match_node(body, text, pos, caps, k);
                };
                let slot = *slot;
                let start = pos;
                let saved = caps[slot];
                let ok = self.match_node(body, text, pos, caps, &mut |end, c| {
                    let previous = c[slot];
                    c[slot] = Some((start, end));
                    if k(end, c) {
                        true
                    } else {
                        c[slot] = previous;
                        false
                    }
                });
                if !ok {
                    caps[slot] = saved;
                }
                ok
            }
            Node::Concat(items) => self.match_seq(items, 0, text, pos, caps, k),
            Node::Alt(branches) => {
                for branch in branches {
                    let mut trial = caps.clone();
                    if self.match_node(branch, text, pos, &mut trial, k) {
                        *caps = trial;
                        return true;
                    }
                }
                false
            }
            Node::Repeat {
                body,
                min,
                max,
                greedy,
            } => self.match_repeat(body, *min, *max, *greedy, 0, text, pos, caps, k),
            Node::Lookahead(body) => {
                let mut trial = caps.clone();
                let mut matched_caps: Option<Vec<Option<(usize, usize)>>> = None;
                let ok = self.match_node(body, text, pos, &mut trial, &mut |_end, c| {
                    matched_caps = Some(c.clone());
                    true
                });
                if let Some(c) = matched_caps {
                    let saved = caps.clone();
                    *caps = c;
                    if k(pos, caps) {
                        true
                    } else {
                        *caps = saved;
                        false
                    }
                } else {
                    false
                }
            }
        }
    }

    fn match_seq(
        &self,
        items: &[Node],
        index: usize,
        text: &str,
        pos: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(usize, &mut Vec<Option<(usize, usize)>>) -> bool,
    ) -> bool {
        if index >= items.len() {
            return k(pos, caps);
        }
        // Match items[index] and continue with the remaining sequence using a
        // continuation closure.
        let rest = &items[index + 1..];
        self.match_node(&items[index], text, pos, caps, &mut |end, c| {
            self.match_seq(rest, 0, text, end, c, k)
        })
    }

    fn is_single_char_node(node: &Node) -> bool {
        matches!(
            node,
            Node::Char(_)
                | Node::Any
                | Node::Class(_)
                | Node::Digit
                | Node::Space
                | Node::Word
                | Node::NotDigit
                | Node::NotSpace
                | Node::NotWord
        )
    }

    fn single_char_matches(&self, node: &Node, ch: char) -> bool {
        match node {
            Node::Char(expected) => self.char_eq(ch, *expected),
            Node::Any => self.options.dotall || ch != '\n',
            Node::Class(class) => {
                if self.options.ignore_case {
                    if class.negated {
                        !class.matches(ch)
                            && !class.matches(ch.to_ascii_lowercase())
                            && !class.matches(ch.to_ascii_uppercase())
                    } else {
                        class.matches(ch)
                            || class.matches(ch.to_ascii_lowercase())
                            || class.matches(ch.to_ascii_uppercase())
                    }
                } else {
                    class.matches(ch)
                }
            }
            Node::Digit => ch.is_ascii_digit(),
            Node::Space => ch.is_whitespace(),
            Node::Word => ch.is_alphanumeric() || ch == '_',
            Node::NotDigit => !ch.is_ascii_digit(),
            Node::NotSpace => !ch.is_whitespace(),
            Node::NotWord => !(ch.is_alphanumeric() || ch == '_'),
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn match_repeat(
        &self,
        body: &Node,
        min: usize,
        max: Option<usize>,
        greedy: bool,
        count: usize,
        text: &str,
        pos: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(usize, &mut Vec<Option<(usize, usize)>>) -> bool,
    ) -> bool {
        if Self::is_single_char_node(body) {
            let mut positions: Vec<usize> = vec![pos];
            let limit = max.unwrap_or(usize::MAX);
            let mut cur = pos;
            while positions.len() - 1 < limit {
                match text[cur..].chars().next() {
                    Some(ch) if self.single_char_matches(body, ch) => {
                        cur += ch.len_utf8();
                        positions.push(cur);
                    }
                    _ => break,
                }
            }
            let available = positions.len() - 1;
            if available < min {
                return false;
            }
            if greedy {
                for i in (min..=available).rev() {
                    let mut trial = caps.clone();
                    if k(positions[i], &mut trial) {
                        *caps = trial;
                        return true;
                    }
                }
            } else {
                for i in min..=available {
                    let mut trial = caps.clone();
                    if k(positions[i], &mut trial) {
                        *caps = trial;
                        return true;
                    }
                }
            }
            return false;
        }
        let can_more = max.map(|m| count < m).unwrap_or(true);
        if !greedy && count >= min {
            let mut trial = caps.clone();
            if k(pos, &mut trial) {
                *caps = trial;
                return true;
            }
        }
        if can_more {
            let saved = caps.clone();
            let mut matched = false;
            let ok = self.match_node(body, text, pos, caps, &mut |end, c| {
                if end == pos && count >= min {
                    // Prevent zero-length infinite loops.
                    return false;
                }
                matched = true;
                self.match_repeat(body, min, max, greedy, count + 1, text, end, c, k)
            });
            if ok {
                return true;
            }
            if !matched {
                *caps = saved;
            } else {
                *caps = saved;
            }
        }
        if greedy && count >= min {
            return k(pos, caps);
        }
        false
    }
}

/// `re.escape`-compatible escaping for literal patterns.
pub fn escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if matches!(
            ch,
            '(' | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '?'
                | '+'
                | '*'
                | '|'
                | '^'
                | '$'
                | '\\'
                | '.'
                | '&'
                | '~'
                | '#'
                | ' '
                | '\t'
                | '\n'
                | '\r'
                | '\u{0b}'
                | '\u{0c}'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn search(pattern: &str, text: &str) -> Result<Option<RegexMatch>, String> {
    Ok(Regex::new(pattern)?.find(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_number_groups() {
        let re = Regex::new(r"metrics=(\d+) names=(\w+)").unwrap();
        let text = "x metrics=42 names=alpha y";
        let m = re.find(text).unwrap();
        assert_eq!(m.group(text, 0), Some("metrics=42 names=alpha"));
        assert_eq!(m.group(text, 1), Some("42"));
        assert_eq!(m.group(text, 2), Some("alpha"));
    }

    #[test]
    fn supports_alternation_quantifiers_and_non_greedy() {
        let re = Regex::new(r"```[^\n]*\n(.*?)\n```").unwrap();
        let text = "```rust\nlet x = 1;\n```";
        let m = re.find(text).unwrap();
        assert_eq!(m.group(text, 1), Some("let x = 1;"));
        let re2 = Regex::new(r"(?:^|_)(?:\d+|\d+_\d+|m\d+)(?:_|$)").unwrap();
        assert!(re2.find("foo_m4_bar").is_some());
        assert!(re2.find("foo_x_bar").is_none());
    }

    #[test]
    fn supports_lookahead_flags_and_anchors() {
        let re = Regex::new(r"(?i)^parallel\s+").unwrap();
        assert!(re.find("Parallel batch").is_some());
        let re2 = Regex::new(r"^[0-9a-f]{64}$").unwrap();
        assert!(re2.full_match(&"a".repeat(64)).is_some());
        assert!(re2.full_match(&"a".repeat(63)).is_none());
    }

    #[test]
    fn splits_and_substitutes() {
        let re = Regex::new(r"\n### ").unwrap();
        assert_eq!(re.split("a\n### b\n### c"), vec!["a", "b", "c"]);
        let re_space = Regex::new(r"\s+").unwrap();
        assert_eq!(re_space.sub("a   b\n c", " "), "a b c");
    }
}
