//! A night written down as the list of choices that made it, one to a line.
//! That is all a saved night is.

use crate::night::{Choice, Pick};

/// `say as soft 2 out quiet 0` or `answer 1`.
pub fn line(c: &Choice) -> String {
    match c {
        Choice::Answer(i) => format!("answer {i}"),
        Choice::Render { picks, quiet } => {
            let mut out = "say".to_string();
            for p in picks {
                out += &match p {
                    Pick::AsIs => " as".to_string(),
                    Pick::Soft => " soft".to_string(),
                    Pick::Sharp => " sharp".to_string(),
                    Pick::Omit => " out".to_string(),
                    Pick::Alt(i) => format!(" {i}"),
                };
            }
            if let Some(q) = quiet {
                out += &format!(" quiet {q}");
            }
            out
        }
    }
}

pub fn read(line: &str) -> Option<Choice> {
    let mut w = line.split_whitespace();
    match w.next()? {
        "answer" => {
            let i = w.next()?.parse().ok()?;
            w.next().is_none().then_some(Choice::Answer(i))
        }
        "say" => {
            let (mut picks, mut quiet) = (vec![], None);
            while let Some(x) = w.next() {
                match x {
                    "as" => picks.push(Pick::AsIs),
                    "soft" => picks.push(Pick::Soft),
                    "sharp" => picks.push(Pick::Sharp),
                    "out" => picks.push(Pick::Omit),
                    "quiet" => quiet = Some(w.next()?.parse().ok()?),
                    n => picks.push(Pick::Alt(n.parse().ok()?)),
                }
            }
            Some(Choice::Render { picks, quiet })
        }
        _ => None,
    }
}

/// `content` says which version of the writing the choices belong to.
pub fn encode(content: u64, choices: &[Choice]) -> String {
    let mut out = format!("interpreter 1\ncontent {content:016x}\n");
    for c in choices {
        out += &line(c);
        out.push('\n');
    }
    out
}

pub fn decode(text: &str) -> Option<(u64, Vec<Choice>)> {
    let mut lines = text.lines();
    if lines.next()? != "interpreter 1" {
        return None;
    }
    let content = u64::from_str_radix(lines.next()?.strip_prefix("content ")?, 16).ok()?;
    let choices: Option<Vec<Choice>> = lines.map(read).collect();
    Some((content, choices?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_night_comes_back_the_same() {
        let c = vec![
            Choice::Render { picks: vec![Pick::AsIs, Pick::Soft, Pick::Sharp, Pick::Omit, Pick::Alt(2)], quiet: None },
            Choice::Answer(3),
            Choice::Render { picks: vec![Pick::Omit], quiet: Some(1) },
        ];
        assert_eq!(decode(&encode(77, &c)), Some((77, c)));
        assert_eq!(decode("something else"), None);
        assert_eq!(decode("interpreter 1\ncontent zz"), None);
        assert_eq!(decode("interpreter 1\ncontent 00\nsay 1 2 quiet"), None);
    }
}
