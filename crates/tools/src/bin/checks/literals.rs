#[derive(Debug, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Number(String),
    TupleIndex,
    Lifetime,
    Punct(char),
}

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    text: &'a str,
    line: usize,
    tokens: Vec<(usize, Token)>,
}

impl Lexer<'_> {
    fn bump(&mut self) -> Option<char> {
        let (_, c) = self.chars.next()?;
        if c == '\n' {
            self.line = self.line.saturating_add(1);
        }
        Some(c)
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|&(_, c)| c)
    }

    fn peek_second(&self) -> Option<char> {
        self.text
            .get(self.chars.clone().next()?.0..)?
            .chars()
            .nth(1)
    }

    fn raw_string_ahead(&self) -> bool {
        self.chars.clone().map(|(_, c)| c).find(|&c| c != '#') == Some('"')
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(c) = self.peek().filter(|&c| keep(c)) {
            taken.push(c);
            self.bump();
        }
        taken
    }

    fn skip_until(&mut self, end: &str) {
        let mut seen = String::new();
        while let Some(c) = self.bump() {
            seen.push(c);
            if seen.ends_with(end) {
                return;
            }
        }
    }

    fn string(&mut self) {
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '"' => return,
                _ => {}
            }
        }
    }

    fn block_comment(&mut self) {
        let mut depth = 1_usize;
        let mut last = '\0';
        while let Some(c) = self.bump() {
            match (last, c) {
                ('/', '*') => {
                    depth = depth.saturating_add(1);
                    last = '\0';
                }
                ('*', '/') => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return;
                    }
                    last = '\0';
                }
                _ => last = c,
            }
        }
    }

    fn word(&mut self) {
        let line = self.line;
        let word = self.take_while(|c| c.is_alphanumeric() || c == '_');
        if matches!(word.as_str(), "r" | "br" | "cr") && self.raw_string_ahead() {
            let hashes = self.take_while(|c| c == '#');
            self.bump();
            self.skip_until(&format!("\"{hashes}"));
        } else if matches!(word.as_str(), "b" | "c") && self.peek() == Some('"') {
            self.bump();
            self.string();
        } else if word == "b" && self.peek() == Some('\'') {
            self.bump();
            self.quote();
        } else {
            self.tokens.push((line, Token::Word(word)));
        }
    }

    fn quote(&mut self) {
        if self.peek() == Some('\\') {
            self.bump();
            self.bump();
            self.take_while(|c| c != '\'');
            self.bump();
        } else if self.peek_second() == Some('\'') {
            self.bump();
            self.bump();
        } else {
            self.take_while(|c| c.is_alphanumeric() || c == '_');
            self.tokens.push((self.line, Token::Lifetime));
        }
    }

    fn number(&mut self, start: usize) {
        let line = self.line;
        let before = self.text.get(..start).unwrap_or_default();
        if before.ends_with('.') && !before.ends_with("..") {
            self.take_while(|c| c.is_ascii_digit());
            self.tokens.push((line, Token::TupleIndex));
            return;
        }
        let mut number = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
        if self.peek() == Some('.') && self.peek_second().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            number.push('.');
            number.push_str(&self.take_while(|c| c.is_ascii_alphanumeric() || c == '_'));
        }
        self.tokens.push((line, Token::Number(number)));
    }
}

pub fn lex(text: &str) -> Vec<(usize, Token)> {
    let mut lexer = Lexer {
        chars: text.char_indices().peekable(),
        text,
        line: 1,
        tokens: Vec::new(),
    };
    while let Some(&(start, c)) = lexer.chars.peek() {
        match c {
            '/' if lexer.peek_second() == Some('/') => {
                lexer.take_while(|c| c != '\n');
            }
            '/' if lexer.peek_second() == Some('*') => {
                lexer.bump();
                lexer.bump();
                lexer.block_comment();
            }
            '"' => {
                lexer.bump();
                lexer.string();
            }
            '\'' => {
                lexer.bump();
                lexer.quote();
            }
            c if c.is_ascii_digit() => lexer.number(start),
            c if c.is_alphabetic() || c == '_' => lexer.word(),
            c => {
                lexer.bump();
                if !c.is_whitespace() {
                    lexer.tokens.push((lexer.line, Token::Punct(c)));
                }
            }
        }
    }
    lexer.tokens
}
