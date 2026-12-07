#[derive(Debug, PartialEq)]
pub struct Message {
    pub prefix: Option<String>,
    pub command: String,
    pub params: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum ParseError {
    Empty,
    NoCommand,
    BadCommand,
}

impl Message {
    pub fn parse(line: &str) -> Result<Message, ParseError> {
        let line = line.trim_start_matches(' ');
        if line.is_empty() {
            return Err(ParseError::Empty);
        }

        let (prefix, rest) = match line.strip_prefix(':') {
            Some(prefixed) => {
                let (prefix, rest) = prefixed.split_once(' ').ok_or(ParseError::NoCommand)?;
                (Some(prefix.to_string()), rest.trim_start_matches(' '))
            }
            None => (None, line),
        };

        let (command, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        if command.is_empty() {
            return Err(ParseError::NoCommand);
        }
        let is_word = command.bytes().all(|b| b.is_ascii_alphabetic());
        let is_numeric = command.len() == 3 && command.bytes().all(|b| b.is_ascii_digit());
        if !is_word && !is_numeric {
            return Err(ParseError::BadCommand);
        }

        let mut params = Vec::new();
        let mut rest = rest.trim_start_matches(' ');
        while !rest.is_empty() {
            if let Some(trailing) = rest.strip_prefix(':') {
                params.push(trailing.to_string());
                break;
            }
            let (param, tail) = rest.split_once(' ').unwrap_or((rest, ""));
            params.push(param.to_string());
            rest = tail.trim_start_matches(' ');
        }

        Ok(Message {
            prefix,
            command: command.to_ascii_uppercase(),
            params,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(prefix: Option<&str>, command: &str, params: &[&str]) -> Result<Message, ParseError> {
        Ok(Message {
            prefix: prefix.map(str::to_string),
            command: command.to_string(),
            params: params.iter().map(|p| p.to_string()).collect(),
        })
    }

    #[test]
    fn parses_command_without_params() {
        assert_eq!(Message::parse("QUIT"), msg(None, "QUIT", &[]));
    }

    #[test]
    fn parses_middle_params() {
        assert_eq!(
            Message::parse("MODE #chan +o nick"),
            msg(None, "MODE", &["#chan", "+o", "nick"])
        );
    }

    #[test]
    fn trailing_param_keeps_spaces() {
        assert_eq!(
            Message::parse("USER guest 0 * :Real Name"),
            msg(None, "USER", &["guest", "0", "*", "Real Name"])
        );
    }

    #[test]
    fn trailing_param_keeps_colons() {
        assert_eq!(
            Message::parse("PRIVMSG #chan ::) a: b"),
            msg(None, "PRIVMSG", &["#chan", ":) a: b"])
        );
    }

    #[test]
    fn empty_trailing_is_an_empty_param() {
        assert_eq!(Message::parse("JOIN :"), msg(None, "JOIN", &[""]));
    }

    #[test]
    fn colon_inside_middle_param_is_literal() {
        assert_eq!(
            Message::parse("PING host:6667"),
            msg(None, "PING", &["host:6667"])
        );
    }

    #[test]
    fn parses_prefix() {
        assert_eq!(
            Message::parse(":nick!user@host PRIVMSG #chan :hello world"),
            msg(Some("nick!user@host"), "PRIVMSG", &["#chan", "hello world"])
        );
    }

    #[test]
    fn parses_numeric_command() {
        assert_eq!(
            Message::parse(":irc.example.org 001 nick :Welcome"),
            msg(Some("irc.example.org"), "001", &["nick", "Welcome"])
        );
    }

    #[test]
    fn uppercases_command() {
        assert_eq!(
            Message::parse("privmsg bob :hi"),
            msg(None, "PRIVMSG", &["bob", "hi"])
        );
    }

    #[test]
    fn ignores_repeated_and_trailing_spaces() {
        assert_eq!(
            Message::parse(":nick  MODE   #chan  +o "),
            msg(Some("nick"), "MODE", &["#chan", "+o"])
        );
    }

    #[test]
    fn rejects_blank_line() {
        assert_eq!(Message::parse(""), Err(ParseError::Empty));
        assert_eq!(Message::parse("   "), Err(ParseError::Empty));
    }

    #[test]
    fn rejects_prefix_without_command() {
        assert_eq!(Message::parse(":nick"), Err(ParseError::NoCommand));
        assert_eq!(Message::parse(":nick  "), Err(ParseError::NoCommand));
    }

    #[test]
    fn rejects_malformed_command() {
        for line in ["JO#IN x", "PRIV1MSG x", "12 x", "1234 x", ":nick :trailing"] {
            assert_eq!(
                Message::parse(line),
                Err(ParseError::BadCommand),
                "{line:?}"
            );
        }
    }
}
