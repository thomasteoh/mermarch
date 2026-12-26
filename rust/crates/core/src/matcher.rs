//! The small pattern language behind `matching`. It follows every way to match
//! at once, so no pattern or text can make it slow.

/// The most steps a pattern can have once `{3,24}` is written out.
const MOST: usize = 2_000;

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// One character from these ranges, or not from them.
    One(Vec<(char, char)>, bool),
    /// Go on from both places.
    Split(usize, usize),
    Go(usize),
    Start,
    End,
    Done,
}

/// Holds literals, `.`, `[a-z]`, `\d`, `\w`, `\s`, groups, `|`, `*`, `+`, `?`,
/// `{m,n}`, `^` and `$`.
#[derive(Clone, Debug, PartialEq)]
pub struct Matcher {
    pub source: String,
    steps: Vec<Step>,
    cost: usize,
}

enum Tree {
    One(Vec<(char, char)>, bool),
    Start,
    End,
    Seq(Vec<Tree>),
    Either(Vec<Tree>),
    Times(Box<Tree>, usize, Option<usize>),
}

struct Reader {
    rs: Vec<char>,
    i: usize,
    depth: usize,
}

type Read<T> = Result<T, String>;

impl Reader {
    fn peek(&self) -> Option<char> {
        self.rs.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        let yes = self.peek() == Some(c);
        self.i += usize::from(yes);
        yes
    }

    fn either(&mut self) -> Read<Tree> {
        self.depth += 1;
        if self.depth > 32 {
            return Err("its brackets are nested more than 32 deep".into());
        }
        let mut all = vec![self.seq()?];
        while self.eat('|') {
            all.push(self.seq()?);
        }
        self.depth -= 1;
        Ok(if all.len() == 1 { all.remove(0) } else { Tree::Either(all) })
    }

    fn seq(&mut self) -> Read<Tree> {
        let mut all = Vec::new();
        while let Some(c) = self.peek().filter(|c| !matches!(c, '|' | ')')) {
            self.i += 1;
            let part = match c {
                '^' => Tree::Start,
                '$' => Tree::End,
                '.' => Tree::One(vec![], true),
                '(' => {
                    if self.peek() == Some('?') {
                        return Err("`(?` isn't supported".into());
                    }
                    let t = self.either()?;
                    if !self.eat(')') {
                        return Err("a `(` is never closed".into());
                    }
                    t
                }
                '[' => self.set()?,
                '\\' => self.escape()?,
                '*' | '+' | '?' => return Err(format!("`{c}` has nothing before it to repeat")),
                c => Tree::One(vec![(c, c)], false),
            };
            all.push(self.times(part)?);
        }
        Ok(Tree::Seq(all))
    }

    fn times(&mut self, t: Tree) -> Read<Tree> {
        let (least, most) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                let Some(end) = self.rs[self.i..].iter().take(12).position(|c| *c == '}') else { return Err("a `{` is never closed".into()) };
                let inside: String = self.rs[self.i + 1..self.i + end].iter().collect();
                self.i += end;
                let n = |s: &str| s.parse::<usize>().ok().filter(|n| *n <= 1000).ok_or("a count needs whole numbers up to 1000, such as `{3,24}`".to_string());
                match inside.split_once(',') {
                    None => (n(&inside)?, Some(n(&inside)?)),
                    Some((a, "")) => (n(a)?, None),
                    Some((a, b)) => (n(a)?, Some(n(b)?)),
                }
            }
            _ => return Ok(t),
        };
        self.i += 1;
        if most.is_some_and(|m| m < least) {
            return Err("a count goes from high to low".into());
        }
        if matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            return Err("two repeats follow each other".into());
        }
        if matches!(t, Tree::Start | Tree::End) {
            return Err("`^` and `$` can't repeat".into());
        }
        Ok(Tree::Times(Box::new(t), least, most))
    }

    fn escape(&mut self) -> Read<Tree> {
        let Some(c) = self.peek() else { return Err("it ends with a `\\`".into()) };
        self.i += 1;
        class(c).map(|(set, not)| Tree::One(set, not)).ok_or(format!("`\\{c}` isn't supported"))
    }

    fn set(&mut self) -> Read<Tree> {
        let not = self.eat('^');
        let mut set = Vec::new();
        loop {
            let Some(c) = self.peek() else { return Err("a `[` is never closed".into()) };
            self.i += 1;
            let from = match c {
                ']' if !set.is_empty() => return Ok(Tree::One(set, not)),
                '\\' => {
                    let Some(c) = self.peek() else { return Err("a `[` is never closed".into()) };
                    self.i += 1;
                    match class(c) {
                        Some((s, false)) if s.len() == 1 && s[0].0 == s[0].1 => c,
                        Some((s, false)) => {
                            set.extend(s);
                            continue;
                        }
                        _ => return Err(format!("`\\{c}` isn't supported inside `[ ]`")),
                    }
                }
                c => c,
            };
            if self.peek() == Some('-') && self.rs.get(self.i + 1).is_some_and(|c| !matches!(c, ']' | '\\')) {
                let to = self.rs[self.i + 1];
                self.i += 2;
                if to < from {
                    return Err(format!("`{from}-{to}` goes backwards"));
                }
                set.push((from, to));
            } else {
                set.push((from, from));
            }
        }
    }
}

fn class(c: char) -> Option<(Vec<(char, char)>, bool)> {
    let digit = vec![('0', '9')];
    let word = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    let space = vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')];
    Some(match c {
        'd' => (digit, false),
        'D' => (digit, true),
        'w' => (word, false),
        'W' => (word, true),
        's' => (space, false),
        'S' => (space, true),
        c if !c.is_alphanumeric() => (vec![(c, c)], false),
        _ => return None,
    })
}

/// `cost` counts work as well as steps, because an empty group can repeat.
fn build(t: &Tree, out: &mut Vec<Step>, cost: &mut usize) -> Read<()> {
    *cost += if let Tree::One(set, _) = t { 1 + set.len() / 4 } else { 1 };
    if *cost > 2 * MOST || out.len() > MOST {
        return Err(format!("it's longer than {MOST} steps once its counts are written out"));
    }
    match t {
        Tree::One(set, not) => out.push(Step::One(set.clone(), *not)),
        Tree::Start => out.push(Step::Start),
        Tree::End => out.push(Step::End),
        Tree::Seq(all) => all.iter().try_for_each(|t| build(t, out, cost))?,
        Tree::Either(all) => {
            let mut ends = Vec::new();
            for (i, t) in all.iter().enumerate() {
                if i == all.len() - 1 {
                    build(t, out, cost)?;
                    break;
                }
                let split = out.len();
                out.push(Step::Split(split + 1, 0));
                build(t, out, cost)?;
                ends.push(out.len());
                out.push(Step::Go(0));
                out[split] = Step::Split(split + 1, out.len());
            }
            let end = out.len();
            ends.into_iter().for_each(|e| out[e] = Step::Go(end));
        }
        Tree::Times(t, least, most) => {
            for _ in 0..*least {
                build(t, out, cost)?;
            }
            match most {
                None => {
                    let split = out.len();
                    out.push(Step::Split(split + 1, 0));
                    build(t, out, cost)?;
                    out.push(Step::Go(split));
                    out[split] = Step::Split(split + 1, out.len());
                }
                Some(most) => {
                    let mut splits = Vec::new();
                    for _ in *least..*most {
                        splits.push(out.len());
                        out.push(Step::Split(0, 0));
                        build(t, out, cost)?;
                    }
                    let end = out.len();
                    splits.into_iter().for_each(|s| out[s] = Step::Split(s + 1, end));
                }
            }
        }
    }
    Ok(())
}

impl Matcher {
    pub fn new(source: &str) -> Result<Self, String> {
        let mut r = Reader { rs: source.chars().collect(), i: 0, depth: 0 };
        if r.rs.len() > MOST {
            return Err(format!("it's longer than {MOST} characters"));
        }
        let t = r.either()?;
        if r.peek().is_some() {
            return Err("a `)` was never opened".into());
        }
        let mut steps = Vec::new();
        let mut cost = 0;
        build(&t, &mut steps, &mut cost)?;
        steps.push(Step::Done);
        Ok(Self { source: source.into(), steps, cost })
    }

    /// How much work one character can take.
    pub fn cost(&self) -> usize {
        self.cost
    }

    /// Whether it matches anywhere in the text. `^` and `$` tie it to the ends.
    pub fn matches(&self, text: &str) -> bool {
        let rs: Vec<char> = text.chars().collect();
        let mut now: Vec<usize> = Vec::new();
        let mut seen = vec![usize::MAX; self.steps.len()];
        for i in 0..=rs.len() {
            now.push(0);
            let mut next = Vec::new();
            while let Some(s) = now.pop() {
                if std::mem::replace(&mut seen[s], i) == i {
                    continue;
                }
                match &self.steps[s] {
                    Step::Done => return true,
                    Step::Go(to) => now.push(*to),
                    Step::Split(a, b) => now.extend([*b, *a]),
                    Step::Start if i == 0 => now.push(s + 1),
                    Step::End if i == rs.len() => now.push(s + 1),
                    Step::One(set, not) if i < rs.len() && set.iter().any(|(a, b)| (*a..=*b).contains(&rs[i])) != *not => next.push(s + 1),
                    _ => {}
                }
            }
            now = next;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Matcher;

    #[test]
    fn patterns() {
        for (p, yes, no) in [
            ("^[a-z0-9]{3,24}$", vec!["stacmelake01", "abc"], vec!["ab", "St", "abcdefghijklmnopqrstuvwxy", "a-b-c"]),
            ("a|bc", vec!["xa", "bcd"], vec!["b", ""]),
            ("^(ab)+c?$", vec!["ab", "ababc"], vec!["", "abcc", "aba"]),
            (r"^\d{2}:\d{2}$", vec!["05:00"], vec!["5:00", "05:000"]),
            (r"^[^\s/]+\.$", vec!["a."], vec!["a b.", "a"]),
            ("^x{2,}$", vec!["xx", "xxxx"], vec!["x"]),
            ("", vec!["", "a"], vec![]),
            ("^(a|)$", vec!["", "a"], vec!["b"]),
            ("^[]a]$", vec!["]", "a"], vec!["b"]),
        ] {
            let m = Matcher::new(p).unwrap_or_else(|e| panic!("{p}: {e}"));
            yes.iter().for_each(|t| assert!(m.matches(t), "{p} should match {t:?}"));
            no.iter().for_each(|t| assert!(!m.matches(t), "{p} shouldn't match {t:?}"));
        }
    }

    #[test]
    fn bad_patterns_say_why() {
        for p in [
            "(",
            ")",
            "[a",
            "[z-a]",
            "*",
            "a**",
            "a{2",
            "a{3,1}",
            "a{9999}",
            r"\q",
            "\\",
            "(?=a)",
            "((a{100}){100}){100}",
            "^*",
            "((((((((){1000}){1000}){1000}){1000}){1000}){1000}){1000}){1000}",
            &"(".repeat(1000),
        ] {
            assert!(Matcher::new(p).is_err(), "{p}");
        }
    }

    #[test]
    fn slow_patterns_stay_fast() {
        let text = "a".repeat(5000) + "!";
        for p in ["^(a+)+$", "^(a|a)*$", "^(a*)*$", "^(a|aa)+$", "(a?){500}a{500}$"] {
            assert!(!Matcher::new(p).unwrap().matches(&text), "{p}");
        }
    }
}
