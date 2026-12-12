use super::ErrorKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Str(String),
    Int(u64),
    Array(Vec<Self>),
    Table(Vec<(String, Self)>),
}

impl Value {
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Str(_) => "string",
            Self::Int(_) => "integer",
            Self::Array(_) => "array",
            Self::Table(_) => "table",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    ArrayHead(String),
    Pair { key: String, value: Value },
}

pub fn line(text: &str) -> Result<Option<Line>, ErrorKind> {
    let mut cursor = Cursor { rest: text };
    cursor.skip_blank();
    if cursor.at_end() {
        return Ok(None);
    }
    let parsed = if cursor.eat_str("[[") {
        let name = cursor.bare_key()?;
        if !cursor.eat_str("]]") {
            return Err(ErrorKind::Syntax("a section head ends with `]]`"));
        }
        Line::ArrayHead(name)
    } else {
        let key = cursor.bare_key()?;
        cursor.skip_blank();
        if !cursor.eat('=') {
            return Err(ErrorKind::Syntax("a key is followed by `=`"));
        }
        let value = cursor.value()?;
        Line::Pair { key, value }
    };
    cursor.skip_blank();
    if cursor.at_end() {
        Ok(Some(parsed))
    } else {
        Err(ErrorKind::Syntax("unexpected text after the value"))
    }
}

struct Cursor<'a> {
    rest: &'a str,
}

const fn is_bare(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}

impl Cursor<'_> {
    fn skip_blank(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
        if self.rest.starts_with('#') {
            self.rest = "";
        }
    }

    const fn at_end(&self) -> bool {
        self.rest.is_empty()
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn eat(&mut self, character: char) -> bool {
        self.rest
            .strip_prefix(character)
            .map(|rest| self.rest = rest)
            .is_some()
    }

    fn eat_str(&mut self, prefix: &str) -> bool {
        self.rest
            .strip_prefix(prefix)
            .map(|rest| self.rest = rest)
            .is_some()
    }

    fn bare_key(&mut self) -> Result<String, ErrorKind> {
        let end = self.rest.find(|character| !is_bare(character));
        let Some((key, rest)) = self.rest.split_at_checked(end.unwrap_or(self.rest.len())) else {
            return Err(ErrorKind::Syntax("expected a key"));
        };
        if key.is_empty() {
            return Err(ErrorKind::Syntax("expected a key"));
        }
        self.rest = rest;
        Ok(key.to_owned())
    }

    fn string(&mut self) -> Result<String, ErrorKind> {
        if !self.eat('"') {
            return Err(ErrorKind::Syntax("expected `\"`"));
        }
        let Some((body, rest)) = self.rest.split_once('"') else {
            return Err(ErrorKind::Syntax("unterminated string"));
        };
        if body.contains(|character: char| character == '\\' || character.is_control()) {
            return Err(ErrorKind::Syntax(
                "strings hold no escapes or control characters",
            ));
        }
        self.rest = rest;
        Ok(body.to_owned())
    }

    fn value(&mut self) -> Result<Value, ErrorKind> {
        self.skip_blank();
        match self.peek() {
            Some('"') => self.string().map(Value::Str),
            Some('[') => self.array(),
            Some('{') => self.table(),
            Some(character) if character.is_ascii_digit() => self.integer(),
            Some(_) | None => Err(ErrorKind::Syntax("expected a value")),
        }
    }

    fn integer(&mut self) -> Result<Value, ErrorKind> {
        let end = self
            .rest
            .find(|character: char| !character.is_ascii_digit());
        let Some((digits, rest)) = self.rest.split_at_checked(end.unwrap_or(self.rest.len()))
        else {
            return Err(ErrorKind::Syntax("expected an integer"));
        };
        if digits.len() > 1 && digits.starts_with('0') {
            return Err(ErrorKind::Syntax("integers have no leading zero"));
        }
        let number = digits
            .parse()
            .map_err(|_| ErrorKind::Syntax("integer out of range"))?;
        self.rest = rest;
        Ok(Value::Int(number))
    }

    fn items<T>(
        &mut self,
        close: char,
        mut item: impl FnMut(&mut Self) -> Result<T, ErrorKind>,
    ) -> Result<Vec<T>, ErrorKind> {
        let mut items = Vec::new();
        self.skip_blank();
        if self.eat(close) {
            return Ok(items);
        }
        items.push(item(self)?);
        self.skip_blank();
        while !self.closed(close)? {
            items.push(item(self)?);
            self.skip_blank();
        }
        Ok(items)
    }

    fn closed(&mut self, close: char) -> Result<bool, ErrorKind> {
        if self.eat(close) {
            return Ok(true);
        }
        if !self.eat(',') {
            return Err(ErrorKind::Syntax("expected `,` or the closing bracket"));
        }
        self.skip_blank();
        Ok(false)
    }

    fn array(&mut self) -> Result<Value, ErrorKind> {
        self.eat('[');
        self.items(']', Self::value).map(Value::Array)
    }

    fn table(&mut self) -> Result<Value, ErrorKind> {
        self.eat('{');
        self.items('}', Self::entry).map(Value::Table)
    }

    fn entry(&mut self) -> Result<(String, Value), ErrorKind> {
        let key = self.bare_key()?;
        self.skip_blank();
        if !self.eat('=') {
            return Err(ErrorKind::Syntax("a key is followed by `=`"));
        }
        Ok((key, self.value()?))
    }
}
