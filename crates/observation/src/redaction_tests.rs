use super::*;
use std::time::{Duration, Instant};

/// The cases in the tasks of `add-macus-instance-detail`: hidden, shown,
/// hidden although harmless, and missed. `✂` marks a cut command line.
const CASES: &[(&str, &str)] = &[
    (
        r#"server --password example-one --port 80"#,
        r#"server --password •••••• --port 80"#,
    ),
    (r#"server --password="#, r#"server --password=••••••"#),
    (
        r#"server --db-password "two words" -v"#,
        r#"server --db-password •••••• -v"#,
    ),
    (
        r#"server --apiKey a1 -DdbPassword=b2 --clientsecret=c3"#,
        r#"server --apiKey •••••• -DdbPassword=•••••• --clientsecret=••••••"#,
    ),
    (
        r#"env PGPASSWORD=example-one API_TOKEN_2=example-two psql"#,
        r#"env PGPASSWORD=•••••• API_TOKEN_2=•••••• psql"#,
    ),
    (
        r#"kubectl create secret generic app --from-literal=password=a,b"#,
        r#"kubectl create secret generic app --from-literal=password=••••••"#,
    ),
    (
        r#"sh -c "./run --token example-one --port 80""#,
        r#"sh -c "./run --token •••••• --port 80""#,
    ),
    (
        r#"psql "host=db password=example-one user=app""#,
        r#"psql "host=db password=•••••• user=app""#,
    ),
    (
        r#"app '{"password":"example one","port":80}'"#,
        r#"app {"password":"••••••","port":80}"#,
    ),
    (
        r#"app '{"password":"one\"two"}'"#,
        r#"app {"password":"••••••"}"#,
    ),
    (
        r#"isql "Server=db;UID=app;PWD=example-one;Port=80""#,
        r#"isql Server=db;UID=app;PWD=••••••;Port=80"#,
    ),
    (
        r#"app postgres://app:example-one@db/main"#,
        r#"app postgres://app:••••••@db/main"#,
    ),
    (
        r#"git clone https://example-one@host.example/repo"#,
        r#"git clone https://••••••@host.example/repo"#,
    ),
    (
        r#"pip install git+https://example-one@host.example/repo"#,
        r#"pip install git+https://••••••@host.example/repo"#,
    ),
    (
        r#"curl "https://host.example/?page=2&access_token=example-one&size=5""#,
        r#"curl https://host.example/?page=2&access_token=••••••&size=5"#,
    ),
    (
        r#"curl -H "Authorization: Bearer example-one" https://host.example"#,
        r#"curl -H "Authorization: ••••••" https://host.example"#,
    ),
    (
        r#"curl -H Authorization: Bearer example-one https://host.example"#,
        r#"curl -H Authorization: •••••• •••••• https://host.example"#,
    ),
    (
        r#"curl -H Authorization:Basic example-one https://host.example"#,
        r#"curl -H Authorization:•••••• •••••• https://host.example"#,
    ),
    (
        r#"sh -c "curl -H 'Authorization: Basic example-one' https://host.example""#,
        r#"sh -c "curl -H 'Authorization: ••••••' https://host.example""#,
    ),
    (
        r#"app "-----BEGIN PRIVATE KEY----- example-one -----END PRIVATE KEY-----" --port 80"#,
        r#"app •••••• --port 80"#,
    ),
    (r#"app eyJleGFtcGxl.ZXhhbXBsZQ.c2ln"#, r#"app ••••••"#),
    (r#"app ghp_example0example0example0"#, r#"app ••••••"#),
    (
        r#"sshpass -p example-one ssh host.example -p 22"#,
        r#"sshpass -p •••••• ssh host.example -p 22"#,
    ),
    (
        r#"mysql -uapp -pexample-one -P 3306"#,
        r#"mysql -uapp -p•••••• -P 3306"#,
    ),
    (
        r#"curl -u app:example-one https://host.example"#,
        r#"curl -u app:•••••• https://host.example"#,
    ),
    (r#"app --token example-o ✂"#, r#"app --token ••••••"#),
    (
        r#"app postgres://app:example-o ✂"#,
        r#"app postgres://••••••"#,
    ),
    (r#"app eyJleGFt ✂"#, r#"app ••••••"#),
    (r#"app ghp_exam ✂"#, r#"app ••••••"#),
    (
        r#"app "-----BEGIN PRIVATE KEY----- example-o" ✂"#,
        r#"app ••••••"#,
    ),
    (r#"server --port 80 -p 80"#, r#"server --port 80 -p 80"#),
    (
        r#"server --key /etc/tls/app.pem --sort-key name"#,
        r#"server --key /etc/tls/app.pem --sort-key name"#,
    ),
    (
        r#"server --password-file /run/app/password --password-stdin"#,
        r#"server --password-file /run/app/password --password-stdin"#,
    ),
    (
        r#"llm --max-tokens 4096 --tokenizer bert"#,
        r#"llm --max-tokens 4096 --tokenizer bert"#,
    ),
    (
        r#"server --auth-mode none --no-auth 80"#,
        r#"server --auth-mode none --no-auth 80"#,
    ),
    (
        r#"server --password --verbose"#,
        r#"server --password --verbose"#,
    ),
    (
        r#"env PWD=/srv/app npm_config_cache_directory=/srv/cache run"#,
        r#"env PWD=/srv/app npm_config_cache_directory=/srv/cache run"#,
    ),
    (
        r#"curl http://host.example:8080/a@b"#,
        r#"curl http://host.example:8080/a@b"#,
    ),
    (
        r#"ssh ssh://git@host.example"#,
        r#"ssh ssh://git@host.example"#,
    ),
    (
        r#"app --credentials /etc/app.json --auth none"#,
        r#"app --credentials •••••• --auth ••••••"#,
    ),
    (
        r#"docker run example/token:1.2"#,
        r#"docker run example/token:••••••"#,
    ),
    (r#"app example-one"#, r#"app example-one"#),
    (r#"server -p example-one"#, r#"server -p example-one"#),
    (
        r#"sudo sshpass -p example-one ssh host.example"#,
        r#"sudo sshpass -p example-one ssh host.example"#,
    ),
    (
        r#"server --password --example-one"#,
        r#"server --password --example-one"#,
    ),
    (
        r#"server --password my example phrase"#,
        r#"server --password •••••• example phrase"#,
    ),
    (
        r#"app postgres://app:exam/ple-one@db/main"#,
        r#"app postgres://app:exam/ple-one@db/main"#,
    ),
];

/// Split a command line as a shell does.
fn split(line: &str) -> Vec<String> {
    let mut arguments = vec![];
    let mut argument: Option<String> = None;
    let mut quote = None;
    let chars = line.chars();
    for c in chars {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => argument.get_or_insert_default().push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                argument.get_or_insert_default();
            }
            (None, ' ') => arguments.extend(argument.take()),
            (None, c) => argument.get_or_insert_default().push(c),
        }
    }
    arguments.extend(argument);
    arguments
}

fn shown(arguments: &[&str]) -> String {
    let arguments: Vec<_> = arguments.iter().map(|a| a.to_string()).collect();
    command(&arguments, false).text().to_owned()
}

/// `VALUE` marks what must not appear.
fn hides(arguments: &[&str]) {
    assert!(arguments.iter().any(|a| a.contains("VALUE9")));
    let arguments: Vec<_> = arguments.iter().map(|a| a.to_string()).collect();
    let line = command(&arguments, false);
    for text in [line.text(), line.spoken(), &format!("{line:?}")] {
        assert!(!text.contains("VALUE9"), "{arguments:?} gave {text}");
    }
    assert!(line.hides() && line.text().contains(MASK));
}

fn keeps(arguments: &[&str]) {
    assert!(shown(arguments).contains("VALUE9"), "{arguments:?}");
}

#[test]
fn each_planned_case_shows_what_the_plan_says() {
    for (line, wanted) in CASES {
        let cut = line.ends_with(" ✂");
        let arguments = split(line.trim_end_matches(" ✂"));
        let masked = command(&arguments, cut);
        assert_eq!(masked.text(), *wanted, "{line}");
        assert_eq!(masked.spoken(), wanted.replace(MASK, "hidden value"));
        assert_eq!(masked.hides(), wanted.contains(MASK), "{line}");
        assert_eq!(format!("{masked:?}"), "Masked(..)");
    }
}

#[test]
fn every_listed_name_suggests_a_secret() {
    let keys = BEFORE_KEY.map(|word| format!("{word}_key"));
    let names = SECRET_ENDINGS.iter().chain(&SECRET_LAST).copied();
    for name in names.chain(keys.iter().map(String::as_str)) {
        let upper = name.to_uppercase();
        hides(&["app", &format!("--{name}"), "VALUE9"]);
        hides(&["app", &format!("-my-{name}"), "VALUE9"]);
        hides(&["app", &format!("--{name}=VALUE9")]);
        hides(&["env", &format!("MY_{upper}_2=VALUE9")]);
        hides(&["app", &format!("a=1; {name}: VALUE9 b")]);
        hides(&["app", &format!("{{\"a\":1,\"{name}\": \"x VALUE9\"}}")]);
        hides(&["app", &format!("https://h.example/?a=1&{name}=VALUE9&b=2")]);
        hides(&["sh", "-c", &format!("run --{name} 'x VALUE9' -v")]);
        for end in DESCRIBES {
            keeps(&["app", &format!("--{name}-{end}"), "VALUE9"]);
            keeps(&["env", &format!("{upper}_{}=VALUE9", end.to_uppercase())]);
        }
    }
}

#[test]
fn names_are_split_into_words() {
    let split = |name: &str| words(name).join(" ");
    assert_eq!(split("dbPassword"), "db password");
    assert_eq!(split("--API_TOKEN_2"), "api token");
    assert_eq!(split("AWS.secretAccessKey"), "aws secret access key");
    assert_eq!(split("PGPASSWORD"), "pgpassword");
    assert_eq!(split("--2-"), "");
    // A word that only contains one of the names is something else.
    for name in ["tokenizer", "authority", "passive", "keyboard", "monkey"] {
        keeps(&["app", &format!("--{name}"), "VALUE9"]);
    }
}

#[test]
fn every_listed_prefix_marks_a_token() {
    for prefix in PREFIXES {
        let token = format!("{prefix}VALUE9{}", "x".repeat(10));
        hides(&["app", &token]);
        hides(&["app", &format!("a,{token},b")]);
        hides(&["sh", "-c", &format!("run {token}")]);
        // Too short, without a digit, or inside another word.
        keeps(&["app", &token[..token.len() - 1]]);
        let word = format!("{prefix}{}", "x".repeat(30));
        assert_eq!(shown(&["app", &word]), format!("app {word}"));
        keeps(&["app", &format!("a{token}")]);
        // The start of one, at the end of a line that was cut.
        let cut = [String::from("app"), format!("{prefix}V")];
        assert_eq!(command(&cut, true).text(), format!("app {MASK}"));
    }
}

#[test]
fn every_listed_program_has_its_password_option() {
    hides(&["/usr/bin/sshpass", "-pVALUE9", "ssh", "host.example"]);
    assert_eq!(
        shown(&["sshpass", "-p", "--x", "ssh", "-p", "22", "-p23"]),
        format!("sshpass -p {MASK} ssh -p 22 -p23")
    );
    for name in ["mysql", "mariadb"] {
        for tool in ["", "dump", "admin", "-dump", "-admin"] {
            let known = tool.is_empty() || (name == "mariadb") == tool.starts_with('-');
            let check = if known { hides } else { keeps };
            check(&[&format!("/usr/bin/{name}{tool}"), "-pVALUE9"]);
        }
        assert_eq!(shown(&[name, "-p", "db"]), format!("{name} -p db"));
    }
    hides(&["redis-cli", "-a", "--VALUE9"]);
    for option in ["-u", "-U", "--user", "--proxy-user"] {
        hides(&["curl", option, "me:VALUE9"]);
        keeps(&["curl", option, "VALUE9"]);
    }
    hides(&["curl", "-ume:VALUE9"]);
    hides(&["curl", "--user=me:VALUE9"]);
    hides(&["curl", "--proxy-user=me:VALUE9"]);
    // The same options of other programs mean something else.
    keeps(&["ls", "-a", "VALUE9"]);
    keeps(&["id", "-u", "me:VALUE9"]);
}

#[test]
fn headers_and_quotes_hide_the_whole_value() {
    hides(&["curl", "-H", "Authorization:Bearer", "VALUE9"]);
    hides(&["curl", "-H", "authorization:", "token", "VALUE9"]);
    hides(&["curl", "-HX-Api-Key: x VALUE9"]);
    hides(&[
        "sh",
        "-c",
        "curl -H \"Authorization: Digest a, b=VALUE9\" x",
    ]);
    hides(&["sh", "-c", "curl -H Authorization:Basic VALUE9 x"]);
    hides(&["sh", "-c", "curl -H Authorization: Basic VALUE9 x"]);
    hides(&["app", "--oauth2-bearer", "VALUE9"]);
    hides(&["app", "x BEARER   'a VALUE9'"]);
    hides(&["app", r#"{\"a\":{\"password\":\"x \\\"VALUE9\"}}"#]);
    hides(&["app", r#"{"a":"password=x VALUE9","b":1}"#]);
    // Options that follow are not the value.
    keeps(&["app", "--auth-type", "bearer", "--VALUE9"]);
    keeps(&["app", "--password", "--VALUE9"]);
    keeps(&["sh", "-c", "app --password --VALUE9"]);
}

#[test]
fn key_blocks_are_hidden_across_arguments() {
    for kind in ["", "RSA ", "EC ", "OPENSSH ", "ENCRYPTED "] {
        let block =
            format!("-----BEGIN {kind}PRIVATE KEY-----\nVALUE9\n-----END {kind}PRIVATE KEY-----");
        assert_eq!(shown(&["app", &block, "-v"]), format!("app {MASK} -v"));
        let mut parts = vec!["app", "x"];
        parts.extend(block.split_whitespace());
        parts.push("--port");
        let line = shown(&parts);
        assert!(line.starts_with("app x ••") && line.ends_with("•• --port"));
        assert!(!line.contains("VALUE9") && !line.contains("KEY"));
    }
    hides(&["gpg", "-----BEGIN PGP PRIVATE KEY BLOCK----- VALUE9"]);
    let two =
        "a -----BEGIN PRIVATE KEY-----x-----END PRIVATE KEY----- b -----BEGIN PRIVATE KEY-----y";
    assert_eq!(shown(&[two]), format!("\"a {MASK} b {MASK}\""));
    keeps(&["app", "-----BEGIN CERTIFICATE----- VALUE9"]);
}

#[test]
fn invisible_characters_cannot_split_a_name_or_value() {
    hides(&["app", "--pass\u{200B}word", "VALUE9"]);
    hides(&["app", "pass\u{7}word=VAL\u{202E}UE9 VALUE9"]);
    hides(&["app", "db_password\n=\nVALUE9"]);
    hides(&["app", "a\npassword\t:\r\nVALUE9"]);
    assert_eq!(shown(&["a\u{0}b\nc\td\u{2028}e"]), "\"ab c d e\"");
}

#[test]
fn a_mask_never_varies_with_the_value() {
    let long = "x".repeat(4000);
    let lines = ["", "a", "a b", "ü\n", &long].map(|v| shown(&["app", "--password", v, "-v"]));
    assert!(lines.iter().all(|line| *line == lines[0]), "{lines:?}");
    let lines = ["", "a", "a b", &long].map(|v| shown(&["app", &format!("--password={v}")]));
    assert!(lines.iter().all(|line| *line == lines[0]));
    // Overlapping rules give one mask.
    let line = shown(&["app", "--token=Bearer ghp_example0example0example0"]);
    assert_eq!(line, format!("app --token={MASK}"));
}

#[test]
fn a_working_directory_follows_the_same_rules() {
    let shown = |path: &str| directory(path).text().to_owned();
    assert_eq!(
        shown("/srv/token=example-one"),
        format!("/srv/token={MASK}")
    );
    assert_eq!(
        shown("/srv/ghp_example0example0example0/a"),
        format!("/srv/{MASK}/a")
    );
    assert_eq!(shown("/srv/sshpass -p a"), "/srv/sshpass -p a");
    for path in ["/", "/home/me/secret", "/srv/my app", "/etc/token"] {
        assert_eq!(shown(path), path);
        assert!(!directory(path).hides());
    }
}

#[test]
fn padding_after_the_last_argument_is_left_out() {
    // A program that renames itself leaves empty arguments behind.
    assert_eq!(shown(&["sshd: me", "", "", ""]), "\"sshd: me\"");
    assert_eq!(shown(&["app", "", "a", ""]), "app \"\" a");
    assert_eq!(
        shown(&["app", "--password", "", ""]),
        format!("app --password {MASK}")
    );
    assert_eq!(shown(&[]), "");
    let given = ["app", "", "a b", ""].map(String::from);
    assert_eq!(full_command(&given), "app \"\" \"a b\"");
}

#[test]
fn the_full_command_has_what_the_mask_hides() {
    let given = ["app", "--password", "one two", "-v"].map(String::from);
    assert_eq!(full_command(&given), "app --password \"one two\" -v");
}

const PIECES: [&str; 34] = [
    "--password",
    "-p",
    "=",
    ":",
    "\"",
    "'",
    "\\",
    "\\\"",
    "://",
    "@",
    "/",
    "eyJ",
    ".",
    "sk-",
    " ",
    "\n",
    "a",
    "9",
    "Bearer ",
    "Basic ",
    "&",
    ";",
    "token",
    "tokens",
    "x y",
    "é",
    "日",
    "🙂",
    "\u{200B}",
    "-----BEGIN PRIVATE KEY-----",
    "-----END PRIVATE KEY-----",
    "-----BEGIN ",
    "https",
    "PWD",
];

#[test]
fn random_input_never_panics() {
    let mut seed = 7u64;
    let mut pick = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let programs = ["app", "sshpass", "mysql", "redis-cli", "curl"];
    for _ in 0..50_000 {
        let mut arguments = vec![programs[pick(programs.len())].to_owned()];
        for _ in 0..pick(6) {
            arguments.push((0..pick(10)).map(|_| PIECES[pick(PIECES.len())]).collect());
        }
        let line = command(&arguments, pick(2) == 0);
        // Masking changes nothing but the masked values.
        assert_eq!(line.hides(), line.text().contains(MASK));
        assert_eq!(line.text().replace(MASK, SPOKEN), line.spoken());
        directory(arguments.last().unwrap());
    }
}

#[test]
fn work_grows_with_the_length_only() {
    // With quadratic work, a single one of these takes minutes.
    let started = Instant::now();
    let mut repeated: Vec<String> = PIECES.iter().map(|p| p.to_string()).collect();
    repeated.extend(
        [
            "token=",
            "x;token=",
            "token:",
            "\"token\":\"",
            "'token: ",
            "tokens=1",
            "--token ",
            "--token \"",
            "a://b:c@",
            "a:",
            "Bearer x",
            "Bearer \"",
            "eyJa-",
            "sk-a-",
            "token = ",
            "-----BEGIN PRIVATE KEY----------END ",
            "Authorization: Basic ",
        ]
        .map(String::from),
    );
    for piece in repeated {
        let text = piece.repeat((1 << 17) / piece.len());
        command(&["app".into(), text.clone()], true);
        directory(&text);
        command(&vec![piece; 10_000], true);
    }
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );
}

/// The rules are those of command lines, over all lines together.
#[test]
fn a_log_keeps_its_lines_and_loses_its_secrets() {
    let lines = [
        "Started with\ttoken=marker-one",
        "",
        "Password:",
        "marker-two",
        "-----BEGIN PRIVATE KEY-----",
        "marker-three",
        "-----END PRIVATE KEY----- after",
        "\u{1b}[31mDone in 12 s\u{202e}",
    ]
    .map(String::from);
    let shown = redact(&lines);
    assert_eq!(shown.len(), lines.len());
    assert!(
        shown.iter().all(|line| !line.contains("marker")),
        "{shown:?}"
    );
    assert_eq!(shown[0], format!("Started with token={MASK}"));
    assert_eq!(shown[6], format!("{MASK} after"));
    assert_eq!(shown[7], "[31mDone in 12 s");
    assert!(redact(&[]).is_empty());
}
