//! Runs the real `srl` binary and checks exit codes and output streams.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

/// The `srl` binary, unaffected by the `SRL_` variables of whoever runs the
/// tests.
fn srl_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_srl"));
    command
        .env_remove("SRL_DIR")
        .env_remove("SRL_NOW")
        .env_remove("SRL_SEED");
    command
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn srl(args: &[&str]) -> Output {
    srl_command().args(args).output().unwrap()
}

/// Runs `srl` with `input` on standard input.
fn srl_with_input(args: &[&str], input: &str) -> Output {
    run_with_input(srl_command(), args, input)
}

/// Runs `srl` as if it were `now`, in UTC, with `input` on standard input.
fn srl_with_input_at(now: &str, args: &[&str], input: &str) -> Output {
    let mut command = srl_command();
    command.env("SRL_NOW", now).env("TZ", "UTC");
    run_with_input(command, args, input)
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn run_with_input(mut command: Command, args: &[&str], input: &str) -> Output {
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn json_lines(output: &Output) -> Vec<serde_json::Value> {
    stdout(output)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn lines(output: &Output) -> Vec<String> {
    stdout(output).lines().map(str::to_owned).collect()
}

/// Creates `collection` in the store at `tmp`, which must succeed.
fn create(tmp: &TempDir, collection: &str) {
    let created = srl(&["create", collection, "--dir", dir(tmp)]);
    assert_eq!(created.status.code(), Some(0), "{}", stderr(&created));
}

#[test]
fn help_succeeds_and_lists_commands() {
    let output = srl(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(stdout.contains("next"));
    assert!(stdout.contains("review"));
    assert!(stdout.contains("notes"));
}

#[test]
fn jsonl_json_and_xml_collections_are_read_and_written_alike() {
    let xml = "<items>\n  <!-- By hand. -->\n  <item id=\"xml1\" see=\"rust.md\">\n    <Q>\n      Does this compile?\n\n          let b = a;\n    </Q>\n    <A>No.</A>\n  </item>\n</items>\n";
    let tmp = store(&[
        ("rust.md", "# Rust\n"),
        (
            "a.jsonl",
            "{\"id\": \"jsl1\", \"Q\": \"q\", \"A\": \"a\"}\n",
        ),
        ("b.json", "[{\"id\": \"jsn1\", \"Q\": \"q\", \"A\": \"a\"}]"),
        ("c.xml", xml),
        (
            ".srl/config.toml",
            "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"**/*.jsonl\", \"**/*.json\", \"**/*.xml\"]\n",
        ),
    ]);
    let found = srl(&["find", "--dir", dir(&tmp)]);
    assert_eq!(found.status.code(), Some(0), "{}", stderr(&found));
    assert_eq!(
        lines(&found),
        [
            "jsl1  a.jsonl  q",
            "jsn1  b.json  q",
            "xml1  c.xml  Does this compile?"
        ]
    );
    let shown = json_lines(&srl(&["show", "xml1", "--json", "--dir", dir(&tmp)]));
    assert_eq!(shown[0]["Q"], "Does this compile?\n\n    let b = a;");
    assert_eq!(shown[0]["context"], "# Rust\n");
    // Shown as any item is, a field of several lines indented under its
    // name.
    assert_eq!(
        stdout(&srl(&["show", "xml1", "--no-context", "--dir", dir(&tmp)])),
        "id: xml1\nkind: qa\nsee: rust.md\ndraft: false\ncreated:\nQ:\n  Does this compile?\n\n      let b = a;\nA: No.\ncollection: c.xml\nsource: items\ncards: xml1\ncontext:\n"
    );
    // An edit changes only the element of its item; an add goes before
    // `</items>`.
    let edited = srl_with_input(
        &["edit", "--stdin", "--dir", dir(&tmp)],
        "{\"id\": \"xml1\", \"see\": \"rust.md\", \"Q\": \"Does this compile?\\n\\n    let b = a;\", \"A\": \"No: `a` < `b`.\"}\n{\"id\": \"jsn1\", \"draft\": true, \"Q\": \"q\", \"A\": \"a\"}\n",
    );
    assert_eq!(edited.status.code(), Some(0), "{}", stderr(&edited));
    let added = srl_with_input(
        &["add", "c.xml", "--stdin", "--dir", dir(&tmp)],
        "{\"id\": \"xml2\", \"created\": \"2026-12-27\", \"Q\": \"Two\\nlines\", \"A\": \"a\"}\n",
    );
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    assert_eq!(
        read(&tmp, "c.xml"),
        "<items>\n  <!-- By hand. -->\n  <item id=\"xml1\" see=\"rust.md\">\n    <Q>\n      Does this compile?\n\n          let b = a;\n    </Q>\n    <A><![CDATA[No: `a` < `b`.]]></A>\n  </item>\n  <item id=\"xml2\" created=\"2026-12-27\">\n    <Q>\n      Two\n      lines\n    </Q>\n    <A>a</A>\n  </item>\n</items>\n"
    );
    assert_eq!(
        read(&tmp, "b.json"),
        "[\n  {\n    \"id\": \"jsn1\",\n    \"draft\": true,\n    \"Q\": \"q\",\n    \"A\": \"a\"\n  }\n]\n"
    );
    // A new collection of each format is created by its extension, empty,
    // and items are added to it as to any other.
    for (path, text) in [
        (
            "new/d.json",
            "[\n  {\n    \"id\": \"new1\",\n    \"created\": \"2026-12-27T14:03:00+00:00\",\n    \"Q\": \"q\",\n    \"A\": \"a\"\n  }\n]\n",
        ),
        (
            "new/e.xml",
            "<items>\n  <item id=\"new2\" created=\"2026-12-27T14:03:00+00:00\">\n    <Q>q</Q>\n    <A>a</A>\n  </item>\n</items>\n",
        ),
    ] {
        let id = if path.ends_with("json") {
            "new1"
        } else {
            "new2"
        };
        create(&tmp, path);
        let added = srl_with_input_at(
            "2026-12-27T14:03:00Z",
            &["add", path, "--stdin", "--dir", dir(&tmp)],
            &format!("{{\"id\": \"{id}\", \"Q\": \"q\", \"A\": \"a\"}}\n"),
        );
        assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
        assert_eq!(read(&tmp, path), text);
    }
    let checked = srl(&["check", "--dir", dir(&tmp)]);
    assert_eq!(checked.status.code(), Some(0), "{}", stderr(&checked));
    // An XML error names its line.
    write(
        &tmp,
        "c.xml",
        "<items>\n  <item drfat=\"true\"><Q>q</Q></item>\n</items>\n",
    );
    let checked = srl(&["check", "--dir", dir(&tmp)]);
    assert_eq!(checked.status.code(), Some(2));
    assert!(
        stderr(&checked).contains("c.xml: line 2: `drfat` is not a header entry"),
        "{}",
        stderr(&checked)
    );
}

#[test]
fn every_format_names_an_item_in_error_by_its_id_or_position() {
    let tmp = store(&[
        ("a.jsonl", "{\"id\": \"jsl1\", \"Q\": \"no answer\"}\n"),
        (
            "b.json",
            "[{\"Q\": \"q\", \"A\": \"a\"}, {\"id\": \"jsn1\", \"Q\": \"no answer\"}]",
        ),
        (
            "c.xml",
            "<items>\n  <item><Q>q</Q><A>a</A></item>\n  <item id=\"xml1\"><Q>no answer</Q></item>\n</items>\n",
        ),
        (
            ".srl/config.toml",
            "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"*.jsonl\", \"*.json\", \"*.xml\"]\n",
        ),
    ]);
    let output = srl(&["check", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    let problems = stderr(&output);
    let problems = problems.lines().collect::<Vec<_>>();
    let answer = "a qa item needs an answer in its field A, unless Q has cloze deletions";
    assert_eq!(
        problems,
        [
            format!("srl: a.jsonl: item jsl1: {answer}"),
            "srl: b.json: item 1: it has no ID; give it one".to_owned(),
            format!("srl: b.json: item jsn1: {answer}"),
            "srl: c.xml: item 1: it has no ID; give it one".to_owned(),
            format!("srl: c.xml: item xml1: {answer}"),
        ]
    );
}

#[test]
fn a_note_srl_gives_no_text_for_is_named_but_not_shown() {
    let tmp = store(&[
        (
            "a.jsonl",
            "{\"id\": \"aaa1\", \"see\": \"paper.pdf\", \"Q\": \"q\", \"A\": \"a\"}\n",
        ),
        (".srl/config.toml", "[context]\ninclude = [\"*.pdf\"]\n"),
    ]);
    write_bytes(&tmp, "paper.pdf", &[0x25, 0x50, 0x44, 0x46, 0xff, 0xfe]);
    let d = dir(&tmp);
    let shown = srl(&["show", "aaa1", "--dir", d]);
    assert_eq!(shown.status.code(), Some(0), "{}", stderr(&shown));
    assert_eq!(
        stdout(&shown),
        "id: aaa1\nkind: qa\nsee: paper.pdf\ndraft: false\ncreated:\nQ: q\nA: a\ncollection: a.jsonl\nsource: items\ncards: aaa1\ncontext:\n"
    );
    let next = json_lines(&srl(&["next", "--json", "--dir", d]));
    assert_eq!(next[0]["see"], "paper.pdf");
    assert_eq!(next[0]["context"], serde_json::Value::Null);
    let notes = srl(&["notes", "--json", "--dir", d]);
    assert_eq!(
        json_lines(&notes),
        [serde_json::json!({"path": "paper.pdf"})]
    );
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn write_bytes(tmp: &TempDir, path: &str, bytes: &[u8]) {
    fs::write(tmp.path().join(path), bytes).unwrap();
}

#[test]
fn usage_errors_exit_with_2() {
    let output = srl(&["review", "a7f3k2", "--rating", "9"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
}

#[test]
fn unknown_commands_exit_with_2_and_explain() {
    let output = srl(&["no-such-command-for-srl-tests"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("no-such-command-for-srl-tests"));
    assert_eq!(output.stdout, b"");
}

/// A temporary directory with a fresh store in it, and `files` written.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn store(files: &[(&str, &str)]) -> TempDir {
    let tmp = TempDir::new().unwrap();
    assert_eq!(srl(&["init", dir(&tmp)]).status.code(), Some(0));
    for (path, text) in files {
        write(&tmp, path, text);
    }
    tmp
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn write(tmp: &TempDir, path: &str, text: &str) {
    let file = tmp.path().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn read(tmp: &TempDir, path: &str) -> String {
    fs::read_to_string(tmp.path().join(path)).unwrap()
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn dir(tmp: &TempDir) -> &str {
    tmp.path().to_str().unwrap()
}

/// Study material: what the items of [`GRAMMAR`] name with `see`.
const GRAMMAR_NOTE: &str = "# 〜をものともせず

Undeterred by (adversity). Admiring tone.
";

const GRAMMAR: &str = r#"{"id":"x7k2m9","see":"japanese/grammar/wo.md","Q":"What does 〜をものともせず mean?","A":"Undeterred by (adversity), braving."}
{"id":"k3m9q1","see":"japanese/grammar/wo.md","Q":"{{c1::周囲の反対}}を{{c1::ものともせず}}、{{c2::彼女::who}}は起業した。","A":"Despite everyone's opposition, she started a company."}
"#;

const FISH: &str = r#"{"id":"tuna01","Q":"鮪","A":"まぐろ — tuna"}
{"id":"saba01","draft":true,"Q":"鯖","A":"さば — mackerel"}
"#;

fn japanese() -> TempDir {
    store(&[
        ("japanese/grammar/wo.md", GRAMMAR_NOTE),
        ("japanese/grammar/wo.jsonl", GRAMMAR),
        ("kanji/fish.jsonl", FISH),
    ])
}

/// Line `n` (from 0) of `text`, with its line ending.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn line(text: &str, n: usize) -> String {
    format!("{}\n", text.lines().nth(n).unwrap())
}

#[test]
fn commands_refuse_a_directory_that_is_not_a_store() {
    let tmp = TempDir::new().unwrap();
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("srl init"));
}

#[test]
fn init_prints_what_it_creates_and_refuses_to_run_twice() {
    let tmp = TempDir::new().unwrap();
    write(&tmp, "notes.md", "Already here.\n");
    let output = srl(&["init", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout(&output);
    assert!(stdout.contains("config.toml"), "{stdout}");
    assert!(stdout.contains("log"), "{stdout}");
    assert!(tmp.path().join(".srl").join("config.toml").is_file());
    assert_eq!(read(&tmp, "notes.md"), "Already here.\n");
    assert_eq!(srl(&["init", dir(&tmp)]).status.code(), Some(2));
}

#[test]
fn init_creates_the_store_given_with_dir() {
    let tmp = TempDir::new().unwrap();
    let output = srl(&["init", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(tmp.path().join(".srl").join("config.toml").is_file());
    let before = srl(&["--dir", dir(&tmp), "init"]);
    assert_eq!(before.status.code(), Some(2), "{}", stderr(&before));
}

#[test]
fn init_dry_run_creates_nothing() {
    let tmp = TempDir::new().unwrap();
    let output = srl(&["init", "--dry-run", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(0));
    assert!(!tmp.path().join(".srl").exists());
}

#[test]
fn find_lists_cards_in_written_order() {
    let tmp = japanese();
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        lines(&output),
        [
            "x7k2m9  japanese/grammar/wo.jsonl  What does 〜をものともせず mean?",
            "k3m9q1.1  japanese/grammar/wo.jsonl  {{c1::周囲の反対}}を{{c1::ものともせず}}、{{c2::彼女::who}}は起業した。",
            "k3m9q1.2  japanese/grammar/wo.jsonl  {{c1::周囲の反対}}を{{c1::ものともせず}}、{{c2::彼女::who}}は起業した。",
            "tuna01  kanji/fish.jsonl  鮪",
            "saba01  kanji/fish.jsonl  鯖",
        ]
    );
}

#[test]
fn ids_written_by_hand_may_have_dashes_and_a_dot_names_the_card() {
    let tmp = store(&[(
        "grammar.jsonl",
        "{\"id\": \"jp-grammar-desu\", \"Q\": \"{{c1::です}} is {{c2::polite}}\"}\n",
    )]);
    let d = dir(&tmp);
    assert_eq!(srl(&["check", "--dir", d]).status.code(), Some(0));
    let cards = |selector: &str| {
        let output = srl(&["find", selector, "--dir", d]);
        lines(&output)
            .iter()
            .map(|line| line.split_whitespace().next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        cards("id:jp-grammar-desu"),
        ["jp-grammar-desu.1", "jp-grammar-desu.2"]
    );
    assert_eq!(cards("id:jp-grammar-desu.2"), ["jp-grammar-desu.2"]);
    // `jp-grammar` is another item, not the start of this one.
    assert_eq!(cards("id:jp-grammar"), Vec::<String>::new());
    let output = srl(&["cards", "jp-grammar-desu.1", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    // A dot is never part of an item ID, and a dash only joins words.
    for bad in ["jp.grammar", "-jp", "jp-", "jp--grammar"] {
        write(
            &tmp,
            "grammar.jsonl",
            &format!("{{\"id\": \"{bad}\", \"Q\": \"a\", \"A\": \"b\"}}\n"),
        );
        let check = srl(&["check", "--dir", d]);
        assert_eq!(check.status.code(), Some(2), "accepted {bad}");
        assert!(
            stderr(&check).contains("grammar.jsonl: line 1:"),
            "{}",
            stderr(&check)
        );
    }
    for bad in [
        "id:jp.grammar.desu",
        "id:jp--grammar",
        "id:jp-grammar-desu.",
    ] {
        assert_eq!(
            srl(&["find", bad, "--dir", d]).status.code(),
            Some(2),
            "accepted {bad}"
        );
    }
}

#[test]
fn find_takes_in_and_negated_terms_and_exits_1_when_nothing_matches() {
    let tmp = japanese();
    let d = dir(&tmp);
    let output = srl(&["find", "in:japanese", "-id:k3m9q1", "--dir", d]);
    assert_eq!(lines(&output).len(), 1);
    assert!(lines(&output)[0].starts_with("x7k2m9"));
    let output = srl(&["find", "in:nothing", "--dir", d]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
}

#[test]
fn collection_takes_one_collection_by_its_whole_name() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(
        &tmp,
        "kanji/more/fish.jsonl",
        "{\"id\":\"iwashi01\",\"Q\":\"鰯\",\"A\":\"いわし — sardine\"}\n",
    );
    assert_eq!(lines(&srl(&["find", "in:fish.jsonl", "--dir", d])).len(), 3);
    assert_eq!(
        lines(&srl(&["find", "collection:kanji/fish.jsonl", "--dir", d])).len(),
        2
    );
    assert_eq!(
        lines(&srl(&[
            "find",
            "collection:kanji/more/fish.jsonl",
            "--dir",
            d
        ]))
        .len(),
        1
    );
    assert_eq!(
        srl(&["find", "collection:fish.jsonl", "--dir", d])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn in_names_collections_not_study_material() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "notes/fish.md", "# Fish\n");
    write(&tmp, "notes/sushi.md", "# Sushi\n");
    // `in:fish` is the collection kanji/fish.jsonl, not the note beside it.
    assert_eq!(lines(&srl(&["find", "in:fish", "--dir", d])).len(), 2);
    // A note holds no items, whatever its name.
    assert_eq!(
        srl(&["find", "in:sushi", "--dir", d]).status.code(),
        Some(1)
    );
    assert_eq!(
        srl(&["find", "in:notes", "--dir", d]).status.code(),
        Some(1)
    );
}

#[test]
fn find_json_prints_one_card_per_line() {
    let tmp = japanese();
    let output = srl(&["find", "id:k3m9q1.2,saba01", "--json", "--dir", dir(&tmp)]);
    assert_eq!(
        json_lines(&output),
        [
            serde_json::json!({"id": "k3m9q1.2", "item": "k3m9q1", "kind": "qa", "see": "japanese/grammar/wo.md", "created": null,
                "collection": "japanese/grammar/wo.jsonl",
                "source": "items", "status": "active", "schedule": "new", "leech": false, "due": null, "suspend_reason": null,
                "suspend_end": null}),
            serde_json::json!({"id": "saba01", "item": "saba01", "kind": "qa", "see": null, "created": null, "collection": "kanji/fish.jsonl",
                "source": "items", "status": "draft", "schedule": "new", "leech": false, "due": null, "suspend_reason": null,
                "suspend_end": null}),
        ]
    );
}

#[test]
fn bad_selectors_exit_with_2_and_explain() {
    let tmp = japanese();
    let output = srl(&["find", "tag:x", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("in, collection, source"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn errors_in_collections_stop_commands_until_fixed() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(
        &tmp,
        "broken.jsonl",
        "{\"id\": \"bad1\", \"darft\": true, \"Q\": \"a\"}\n{\"Q\": \"no id\", \"A\": \"x\"}\n",
    );
    for args in [
        &["find"][..],
        &["next"],
        &["stats"],
        &["review", "x7k2m9", "--rating", "3"],
    ] {
        let output = srl(&[args, &["--dir", d]].concat());
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let stderr = stderr(&output);
        assert!(
            stderr.contains("broken.jsonl: line 1: `darft` is neither a header entry"),
            "{stderr}"
        );
        assert!(
            stderr.contains("broken.jsonl: item 1: it has no ID; give it one"),
            "{stderr}"
        );
    }
    let check = srl(&["check", "--dir", d]);
    assert_eq!(check.status.code(), Some(2));
    assert!(stderr(&check).contains("broken.jsonl: line 1:"));
    // Writes are refused too, and change nothing.
    let before = read(&tmp, "broken.jsonl");
    let refused = srl(&["accept", "--dir", d]);
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(read(&tmp, "broken.jsonl"), before);
    write(
        &tmp,
        "broken.jsonl",
        "{\"id\": \"fixed1\", \"Q\": \"no id\", \"A\": \"x\"}\n",
    );
    assert_eq!(srl(&["check", "--dir", d]).status.code(), Some(0));
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(0));
}

#[test]
fn show_prints_the_item_and_the_file_its_see_names() {
    let tmp = japanese();
    let d = dir(&tmp);
    let output = srl(&["show", "k3m9q1.2", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "id: k3m9q1\nkind: qa\nsee: japanese/grammar/wo.md\ndraft: false\ncreated:\n\
         Q: {{c1::周囲の反対}}を{{c1::ものともせず}}、{{c2::彼女::who}}は起業した。\n\
         A: Despite everyone's opposition, she started a company.\n\
         collection: japanese/grammar/wo.jsonl\nsource: items\ncards: k3m9q1.1, k3m9q1.2\n\
         context:\n  # 〜をものともせず\n\n  Undeterred by (adversity). Admiring tone.\n"
    );
    let shown = srl(&["show", "x7k2m9", "--json", "--dir", d]);
    let shown = &json_lines(&shown)[0];
    assert_eq!(shown["kind"], "qa");
    assert_eq!(shown["Q"], "What does 〜をものともせず mean?");
    assert_eq!(shown["cards"], serde_json::json!(["x7k2m9"]));
    assert_eq!(shown["see"], "japanese/grammar/wo.md");
    assert_eq!(shown["context"], GRAMMAR_NOTE);
    let keys = shown
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect::<Vec<_>>())
        .unwrap_or_default();
    assert_eq!(
        keys,
        [
            "id",
            "kind",
            "see",
            "draft",
            "created",
            "Q",
            "A",
            "collection",
            "source",
            "cards",
            "context"
        ]
    );
    // --no-context leaves it out.
    let plain = srl(&["show", "x7k2m9", "--no-context", "--dir", d]);
    assert_eq!(
        stdout(&plain),
        "id: x7k2m9\nkind: qa\nsee: japanese/grammar/wo.md\ndraft: false\ncreated:\n\
         Q: What does 〜をものともせず mean?\nA: Undeterred by (adversity), braving.\n\
         collection: japanese/grammar/wo.jsonl\nsource: items\ncards: x7k2m9\ncontext:\n"
    );
    // A draft says so, and an item without `see` names no note.
    let draft = srl(&["show", "saba01", "--dir", d]);
    assert_eq!(
        stdout(&draft),
        "id: saba01\nkind: qa\nsee:\ndraft: true\ncreated:\nQ: 鯖\nA: さば — mackerel\ncollection: kanji/fish.jsonl\nsource: items\ncards: saba01\ncontext:\n"
    );
    let none = srl(&["show", "x7k2m9", "--no-context", "--json", "--dir", d]);
    assert_eq!(json_lines(&none)[0]["context"], serde_json::Value::Null);
    // An item without `see` has no context.
    let none = srl(&["show", "tuna01", "--json", "--dir", d]);
    assert_eq!(json_lines(&none)[0]["context"], serde_json::Value::Null);
}

#[test]
fn show_reports_unknown_ids_and_fails() {
    let tmp = japanese();
    let output = srl(&["show", "x7k2m9", "zzz999", "x7k2m9.1", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("x7k2m9"));
    let stderr = stderr(&output);
    assert!(stderr.contains("zzz999"), "{stderr}");
    assert!(stderr.contains("x7k2m9.1"), "{stderr}");
}

#[test]
fn cards_prints_the_cards_of_items_and_cards() {
    let tmp = japanese();
    let output = srl(&["cards", "k3m9q1", "--dir", dir(&tmp)]);
    assert_eq!(
        stdout(&output),
        "k3m9q1.1\n==[...]==を==[...]==、彼女は起業した。\n---\n==周囲の反対==を==ものともせず==、彼女は起業した。\n---\nDespite everyone's opposition, she started a company.\n\nk3m9q1.2\n周囲の反対をものともせず、==[who]==は起業した。\n---\n周囲の反対をものともせず、==彼女==は起業した。\n---\nDespite everyone's opposition, she started a company.\n"
    );
    let one = srl(&["cards", "k3m9q1.2", "--json", "--dir", dir(&tmp)]);
    let cards = json_lines(&one);
    assert_eq!(cards.len(), 1);
    assert_eq!(
        cards[0],
        serde_json::json!({
            "id": "k3m9q1.2",
            "prompt": "周囲の反対をものともせず、==[who]==は起業した。",
            "prompt_revealed": "周囲の反対をものともせず、==彼女==は起業した。",
            "answer": "Despite everyone's opposition, she started a company.",
        })
    );
}

#[test]
fn add_writes_items_with_their_header_entries() {
    let tmp = japanese();
    let d = dir(&tmp);
    let input = "{\"Q\": \"Use 〜をものともせず\\nabout football.\", \"A\": \"…\", \"see\": \"japanese/grammar/wo.md\", \"draft\": true}\n{\"Q\": \"{{c1::嵐}}をものともせず\", \"draft\": true}\n";
    let args = ["add", "generated/wo.jsonl", "--stdin", "--dir", d];
    // Only to a collection that exists: srl create makes it, and says in
    // which source.
    let missing = srl_with_input(&args, input);
    assert_eq!(missing.status.code(), Some(2));
    assert_eq!(
        stderr(&missing),
        "srl: cannot add to generated/wo.jsonl: no collection has this name; create it with \
         `srl create`, or give one `srl collections` lists; nothing was added\n"
    );
    let dry = srl(&["create", "generated/wo.jsonl", "--dry-run", "--dir", d]);
    assert_eq!(stdout(&dry), "generated/wo.jsonl  items\n");
    assert!(!tmp.path().join("generated").exists());
    let created = srl(&["create", "generated/wo.jsonl", "--dir", d]);
    assert_eq!(created.status.code(), Some(0), "{}", stderr(&created));
    assert_eq!(stdout(&created), "generated/wo.jsonl  items\n");
    assert_eq!(read(&tmp, "generated/wo.jsonl"), "");
    let again = srl(&["create", "generated/wo.jsonl", "--dir", d]);
    assert_eq!(again.status.code(), Some(2));
    assert_eq!(
        stderr(&again),
        "srl: cannot create generated/wo.jsonl: it exists already, in the source items; \
         nothing was created\n"
    );
    // An item without `created` is created now, to the second, with the
    // local offset; one given keeps it.
    let now = "2026-12-27T14:03:09Z";
    let input = format!("{input}{{\"Q\": \"q\", \"A\": \"a\", \"created\": \"2020-01-02\"}}\n");
    let dry = srl_with_input_at(now, &[&args[..], &["--dry-run"]].concat(), &input);
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    assert!(
        stdout(&dry).contains(
            "\"see\":\"japanese/grammar/wo.md\",\"draft\":true,\"created\":\"2026-12-27T14:03:09+00:00\",\"Q\":\"Use 〜をものともせず\\nabout football.\""
        ),
        "{}",
        stdout(&dry)
    );
    assert_eq!(stdout(&dry).matches("\"see\":").count(), 1);
    assert_eq!(
        stdout(&dry)
            .matches("\"created\":\"2026-12-27T14:03:09+00:00\"")
            .count(),
        2
    );
    assert!(stdout(&dry).contains("\"created\":\"2020-01-02\""));
    assert_eq!(read(&tmp, "generated/wo.jsonl"), "");
    let added = srl_with_input_at(now, &args, &input);
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    let ids = lines(&added);
    assert_eq!(ids.len(), 3);
    let shown = srl(&["show", &ids[2], "--json", "--dir", d]);
    assert_eq!(json_lines(&shown)[0]["created"], "2020-01-02");
    let found = srl(&["find", &format!("id:{}", ids[0]), "--json", "--dir", d]);
    assert_eq!(
        json_lines(&found)[0]["created"],
        "2026-12-27T14:03:09+00:00"
    );
    let drafts = srl(&["find", "in:generated", "is:draft", "--dir", d]);
    assert_eq!(lines(&drafts).len(), 2);
    let context = srl(&["show", &ids[0], "--json", "--dir", d]);
    assert!(
        json_lines(&context)[0]["context"]
            .as_str()
            .unwrap()
            .contains("Admiring tone")
    );
}

#[test]
fn one_bad_line_adds_nothing() {
    let tmp = japanese();
    create(&tmp, "a.jsonl");
    let output = srl_with_input(
        &["add", "a.jsonl", "--stdin", "--dir", dir(&tmp)],
        "{\"Q\": \"q\", \"A\": \"a\"}\n{\"Q\": \"no answer\"}\n",
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("line 2"), "{}", stderr(&output));
    assert_eq!(read(&tmp, "a.jsonl"), "");
}

#[test]
fn drafts_move_through_accept_and_cards_through_suspend() {
    let tmp = japanese();
    let d = dir(&tmp);
    assert_eq!(srl(&["next", "id:saba01", "--dir", d]).stdout, b"");
    let accepted = srl(&["accept", "in:fish", "--dir", d]);
    assert_eq!(lines(&accepted), ["saba01"]);
    assert_eq!(
        read(&tmp, "kanji/fish.jsonl"),
        FISH.replace("\"draft\":true,", "")
    );
    assert_eq!(
        srl(&["accept", "in:fish", "--dir", d]).status.code(),
        Some(1)
    );
    let suspended = srl(&["suspend", "id:k3m9q1.2,tuna01", "--dir", d]);
    assert_eq!(lines(&suspended), ["k3m9q1.2", "tuna01"]);
    let found = srl(&["find", "is:suspended", "--dir", d]);
    assert_eq!(lines(&found).len(), 2);
    let back = srl(&["unsuspend", "--dir", d]);
    assert_eq!(lines(&back), ["k3m9q1.2", "tuna01"]);
    // Suspending never changes a collection.
    assert!(!read(&tmp, "kanji/fish.jsonl").contains("suspend"));
}

#[test]
fn a_suspension_keeps_its_reason_until_another_replaces_it() {
    let tmp = japanese();
    let d = dir(&tmp);
    let reason = |tmp: &TempDir| {
        json_lines(&srl(&["find", "id:tuna01", "--json", "--dir", dir(tmp)]))[0]["suspend_reason"]
            .clone()
    };
    assert_eq!(reason(&tmp), serde_json::Value::Null);
    srl(&[
        "suspend",
        "id:tuna01",
        "--reason",
        "too hard\nfor now",
        "--dir",
        d,
    ]);
    assert_eq!(reason(&tmp), "too hard\nfor now");
    // Without a reason, a suspended card is left alone; with one, it is
    // suspended again.
    let again = srl(&["suspend", "id:tuna01", "--dir", d]);
    assert_eq!(again.status.code(), Some(1));
    let again = srl(&["suspend", "id:tuna01", "--reason", "split it", "--dir", d]);
    assert_eq!(lines(&again), ["tuna01"]);
    assert_eq!(reason(&tmp), "split it");
    let log = lines(&srl(&["log", "id:tuna01", "--dir", d]));
    assert!(log[0].ends_with("  tuna01  suspend  too hard"), "{log:?}");
    assert!(log[1].ends_with("  tuna01  suspend  split it"), "{log:?}");
    srl(&["unsuspend", "id:tuna01", "--dir", d]);
    assert_eq!(reason(&tmp), serde_json::Value::Null);
}

#[test]
fn a_suspension_for_days_ends_by_itself() {
    let tmp = japanese();
    let d = dir(&tmp);
    let day = "2026-01-05T09:00:00Z";
    let two_days_later = "2026-01-07T09:00:00Z";
    let found = |now: &str| {
        json_lines(&srl_at(now, &["find", "id:tuna01", "--json", "--dir", d])).remove(0)
    };
    // A suspension until it is unsuspended, then one for two days: the
    // last one decides.
    srl_at(day, &["suspend", "id:tuna01", "--dir", d]);
    let suspended = srl_at(
        day,
        &[
            "suspend",
            "id:tuna01",
            "--days",
            "2",
            "--reason",
            "later",
            "--dir",
            d,
        ],
    );
    assert_eq!(lines(&suspended), ["tuna01"], "{}", stderr(&suspended));
    let during = found("2026-01-06T09:00:00Z");
    assert_eq!(during["status"], "suspended");
    assert_eq!(during["suspend_reason"], "later");
    assert_eq!(during["suspend_end"], "2026-01-07");
    let after = found(two_days_later);
    assert_eq!(after["status"], "active");
    assert_eq!(after["suspend_reason"], serde_json::Value::Null);
    assert_eq!(after["suspend_end"], serde_json::Value::Null);
    let next = srl_at(two_days_later, &["next", "id:tuna01", "--dir", d]);
    assert_eq!(next.status.code(), Some(0), "{}", stderr(&next));
    // Nothing to unsuspend once it has ended.
    let back = srl_at(two_days_later, &["unsuspend", "id:tuna01", "--dir", d]);
    assert_eq!(back.status.code(), Some(1));
    let log = lines(&srl(&["log", "id:tuna01", "--dir", d]));
    assert!(
        log[1].ends_with("  tuna01  suspend  2 days  later"),
        "{log:?}"
    );
    // A suspension without days makes one for days last.
    srl_at(day, &["suspend", "id:tuna01", "--days", "1", "--dir", d]);
    let again = srl_at(day, &["suspend", "id:tuna01", "--dir", d]);
    assert_eq!(lines(&again), ["tuna01"]);
    assert_eq!(found(two_days_later)["status"], "suspended");
    // Days are 1 to 36500.
    for days in ["0", "36501", "x"] {
        let refused = srl(&["suspend", "id:tuna01", "--days", days, "--dir", d]);
        assert_eq!(refused.status.code(), Some(2), "{days}");
    }
}

#[test]
fn edit_stdin_replaces_the_items_in_place() {
    let tmp = japanese();
    let d = dir(&tmp);
    let output = srl_with_input(
        &["edit", "--stdin", "--dir", d],
        "{\"id\": \"x7k2m9\", \"Q\": \"What does 〜をものともせず mean?\", \"A\": \"Braving.\"}\n",
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(lines(&output), ["x7k2m9"]);
    assert_eq!(
        read(&tmp, "japanese/grammar/wo.jsonl"),
        format!(
            "{{\"id\":\"x7k2m9\",\"Q\":\"What does 〜をものともせず mean?\",\"A\":\"Braving.\"}}\n{}",
            line(GRAMMAR, 1)
        )
    );
    // What `srl show --json` prints goes back as it is, and the item keeps
    // its place.
    let shown = stdout(&srl(&["show", "tuna01", "--json", "--dir", d]));
    let changed = shown.replace("まぐろ — tuna", "まぐろ");
    let output = srl_with_input(&["edit", "--stdin", "--dir", d], &changed);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        read(&tmp, "kanji/fish.jsonl"),
        FISH.replace("まぐろ — tuna", "まぐろ")
    );
    let wrong = srl_with_input(
        &["edit", "--stdin", "--dir", d],
        "{\"id\": \"other\", \"Q\": \"q\", \"A\": \"a\"}\n",
    );
    assert_eq!(wrong.status.code(), Some(2));
    assert!(stderr(&wrong).contains("line 1"), "{}", stderr(&wrong));
}

#[test]
fn see_names_study_material_and_items_without_it_have_no_context() {
    let tmp = japanese();
    let d = dir(&tmp);
    let items = "{\"id\": \"tai001\", \"Q\": \"鯛\", \"A\": \"たい — sea bream\"}\n{\"id\": \"wo0001\", \"see\": \"japanese/grammar/wo.md\", \"Q\": \"{{c1::嵐}}をものともせず\"}\n";
    write(&tmp, "generated/items.jsonl", items);
    let found = srl(&["find", "in:generated", "--dir", d]);
    let found = lines(&found);
    assert_eq!(found.len(), 2);
    assert!(found[1].starts_with("wo0001.1  generated/items.jsonl  "));
    // Without `see`, an item has no context: its collection is data.
    let own = srl(&["show", "tai001", "--json", "--dir", d]);
    assert_eq!(json_lines(&own)[0]["context"], serde_json::Value::Null);
    let own = next_card(d, &["id:tai001"]);
    assert_eq!(own["collection"], "generated/items.jsonl");
    assert_eq!(own["see"], serde_json::Value::Null);
    assert_eq!(own["context"], serde_json::Value::Null);
    let seen = next_card(d, &["id:wo0001"]);
    assert_eq!(seen["see"], "japanese/grammar/wo.md");
    assert_eq!(seen["context"], GRAMMAR_NOTE);
    // A collection is no study material: `see` can't name it, and neither
    // a file that isn't there or a file outside `[context]`.
    write(&tmp, "notes/table.csv", "a,b\n");
    create(&tmp, "fish.jsonl");
    for (see, reason) in [
        ("generated/items.jsonl", "is not study material"),
        ("notes/table.csv", "is not study material"),
        ("notes/missing.md", "names no file of the store"),
        ("../wo.md", "is not a path relative to the store's folder"),
    ] {
        let input =
            format!("{{\"Q\": \"Which fish?\", \"A\": \"Sea bream.\", \"see\": \"{see}\"}}\n");
        let added = srl_with_input(&["add", "fish.jsonl", "--stdin", "--dir", d], &input);
        assert_eq!(added.status.code(), Some(2), "accepted {see}");
        assert!(stderr(&added).contains(reason), "{see}: {}", stderr(&added));
    }
    assert_eq!(read(&tmp, "fish.jsonl"), "");
    // `[context]` chooses the files of study material.
    write(
        &tmp,
        ".srl/config.toml",
        "[context]\ninclude = [\"**/*.md\", \"notes/*.csv\"]\n",
    );
    let input = "{\"Q\": \"Which fish?\", \"A\": \"Sea bream.\", \"see\": \"notes/table.csv\"}\n";
    let added = srl_with_input(&["add", "fish.jsonl", "--stdin", "--dir", d], input);
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    let shown = srl(&["show", &lines(&added)[0], "--json", "--dir", d]);
    assert_eq!(json_lines(&shown)[0]["context"], "a,b\n");
    // A file that is not UTF-8 is study material with no text to show.
    fs::write(tmp.path().join("notes/table.csv"), [0xff, 0xfe, 0x00]).unwrap();
    let shown = srl(&["show", &lines(&added)[0], "--json", "--dir", d]);
    assert_eq!(shown.status.code(), Some(0), "{}", stderr(&shown));
    assert_eq!(json_lines(&shown)[0]["context"], serde_json::Value::Null);
    // A `see` whose file is gone is an error in the store.
    fs::remove_file(tmp.path().join("notes/table.csv")).unwrap();
    let broken = srl(&["find", "--dir", d]);
    assert_eq!(broken.status.code(), Some(2));
    assert!(
        stderr(&broken).contains("fish.jsonl: item "),
        "{}",
        stderr(&broken)
    );
    assert!(
        stderr(&broken).contains("`see` notes/table.csv names no file of the store"),
        "{}",
        stderr(&broken)
    );
    // An invalid line stops every command that reads items.
    write(&tmp, "fish.jsonl", "");
    write(&tmp, "generated/items.jsonl", "{\"Q\": \"q\", \"B\": 1}\n");
    let broken = srl(&["find", "--dir", d]);
    assert_eq!(broken.status.code(), Some(2));
    assert!(
        stderr(&broken).contains("generated/items.jsonl: line 1:"),
        "{}",
        stderr(&broken)
    );
}

#[test]
fn notes_lists_the_study_material_without_reading_any_item() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "notes/b.txt", "Text.\n");
    write(&tmp, "notes/c.pdf", "%PDF");
    write(&tmp, ".obsidian/x.md", "Hidden.\n");
    write(&tmp, "broken.jsonl", "not json\n");
    let output = srl(&["notes", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(lines(&output), ["japanese/grammar/wo.md", "notes/b.txt"]);
    let output = srl(&["notes", "--json", "--dir", d]);
    assert_eq!(
        json_lines(&output),
        [
            serde_json::json!({"path": "japanese/grammar/wo.md"}),
            serde_json::json!({"path": "notes/b.txt"}),
        ]
    );
    write(
        &tmp,
        ".srl/config.toml",
        "[context]\ninclude = [\"notes/**\"]\nexclude = [\"**/*.txt\"]\n",
    );
    assert_eq!(lines(&srl(&["notes", "--dir", d])), ["notes/c.pdf"]);
    let empty = store(&[]);
    assert_eq!(srl(&["notes", "--dir", dir(&empty)]).status.code(), Some(1));
}

#[test]
fn check_warns_of_likely_mistakes_and_reports_errors_in_lines() {
    let tmp = store(&[(
        "items.jsonl",
        "{\"id\": \"abc\", \"Q\": \"{{C1::upper}}\", \"A\": \"a\"}\n",
    )]);
    let d = dir(&tmp);
    let check = srl(&["check", "--dir", d]);
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert!(
        stderr(&check)
            .starts_with("srl: warning: items.jsonl: item abc: a line of Q looks like a cloze"),
        "{}",
        stderr(&check)
    );
    write(
        &tmp,
        "items.jsonl",
        "{\"id\": \"abc\", \"Q\": \"q\", \"A\": \"a\"}\n\n{\"id\": \"abd\", \"Q\": \"q\", \"Q\": \"r\"}\n[1]\n",
    );
    let check = srl(&["check", "--dir", d]);
    assert_eq!(check.status.code(), Some(2));
    let problems = stderr(&check);
    assert!(problems.contains("items.jsonl: line 3: "), "{problems}");
    assert!(problems.contains("appears twice"), "{problems}");
    assert!(problems.contains("items.jsonl: line 4: "), "{problems}");
}

#[test]
fn edit_dry_run_prints_the_ids_and_empty_input_finds_nothing() {
    let tmp = japanese();
    let d = dir(&tmp);
    let input = "{\"id\": \"tuna01\", \"Q\": \"鮪\", \"A\": \"まぐろ\"}\n{\"id\": \"x7k2m9\", \"Q\": \"q\", \"A\": \"a\"}\n";
    let dry = srl_with_input(&["edit", "--stdin", "--dry-run", "--dir", d], input);
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    assert_eq!(lines(&dry), ["tuna01", "x7k2m9"]);
    assert_eq!(read(&tmp, "kanji/fish.jsonl"), FISH);
    let empty = srl_with_input(&["edit", "--stdin", "--dir", d], "\n");
    assert_eq!(empty.status.code(), Some(1), "{}", stderr(&empty));
}

fn next_card(d: &str, extra: &[&str]) -> serde_json::Value {
    let output = srl(&[&["next", "--json", "--dir", d][..], extra].concat());
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    json_lines(&output).remove(0)
}

#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn record(d: &str, card: &serde_json::Value, rating: u8) {
    let id = card["id"].as_str().unwrap();
    let output = srl(&["review", id, "--rating", &rating.to_string(), "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn the_study_loop_records_reviews_and_holds_back_siblings() {
    let tmp = japanese();
    let d = dir(&tmp);
    let first = next_card(d, &[]);
    assert_eq!(first["id"], "x7k2m9");
    assert_eq!(first["prompt"], "What does 〜をものともせず mean?");
    record(d, &first, 3);
    let second = next_card(d, &[]);
    assert_eq!(second["id"], "k3m9q1.1");
    record(d, &second, 1);
    // k3m9q1.2 waits for tomorrow: its sibling was reviewed today.
    let third = next_card(d, &[]);
    assert_eq!(third["id"], "tuna01");
    record(d, &third, 4);
    let none = srl(&["next", "--dir", d]);
    assert_eq!(none.status.code(), Some(1));
    let log = json_lines(&srl(&["log", "--json", "--dir", d]));
    assert_eq!(log.len(), 3);
    assert_eq!(log[1]["card"], "k3m9q1.1");
    assert_eq!(log[1]["hash"].as_str().unwrap().len(), 12);
    let text = srl(&["log", "id:k3m9q1", "--dir", d]);
    assert!(
        stdout(&text).ends_with("  k3m9q1.1  review  1\n"),
        "{}",
        stdout(&text)
    );
}

#[test]
fn next_json_gives_the_card_with_its_state_collection_and_context() {
    let tmp = japanese();
    let d = dir(&tmp);
    let first = next_card(d, &[]);
    assert_eq!(
        first,
        serde_json::json!({
            "id": "x7k2m9",
            "prompt": "What does 〜をものともせず mean?",
            "prompt_revealed": null,
            "answer": "Undeterred by (adversity), braving.",
            "schedule": "new",
            "leech": false,
            "kind": "qa",
            "collection": "japanese/grammar/wo.jsonl",
            "source": "items",
            "see": "japanese/grammar/wo.md",
            "context": GRAMMAR_NOTE,
        })
    );
    let none = next_card(d, &["--no-context"]);
    assert_eq!(none["see"], "japanese/grammar/wo.md");
    assert_eq!(none["context"], serde_json::Value::Null);
}

#[test]
fn the_new_card_limit_holds_back_new_cards() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, ".srl/config.toml", "[schedule]\nnew_per_day = 1\n");
    record(d, &next_card(d, &[]), 3);
    assert_eq!(srl(&["next", "--dir", d]).status.code(), Some(1));
}

#[test]
fn reviews_need_cards_and_dry_runs_write_nothing() {
    let tmp = japanese();
    let d = dir(&tmp);
    let item_only = srl(&["review", "k3m9q1", "--rating", "3", "--dir", d]);
    assert_eq!(item_only.status.code(), Some(2));
    assert!(
        stderr(&item_only).contains("one card"),
        "{}",
        stderr(&item_only)
    );
    let dry = srl(&[
        "review",
        "k3m9q1.1",
        "--rating",
        "2",
        "--dry-run",
        "--dir",
        d,
    ]);
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    let events = json_lines(&dry);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["card"], "k3m9q1.1");
    assert_eq!(events[0]["rating"], 2);
    assert_eq!(srl(&["log", "--dir", d]).status.code(), Some(1));
}

#[test]
fn bad_reviews_record_nothing() {
    let tmp = japanese();
    let d = dir(&tmp);
    for args in [
        &["review", "x7k2m9", "--rating", "5"][..],
        &["review", "zzz999", "--rating", "3"],
        &["review", "x7k2m9"],
        &["review", "x7k2m9", "tuna01", "--rating", "3"],
    ] {
        let output = srl(&[args, &["--dir", d]].concat());
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
    assert_eq!(srl(&["log", "--dir", d]).status.code(), Some(1));
}

#[test]
fn a_mistyped_option_changes_nothing_and_prints_nothing() {
    let tmp = japanese();
    let d = dir(&tmp);
    let reviewed = srl(&["review", "tuna01", "--rating", "3", "--dir", d]);
    assert_eq!(reviewed.status.code(), Some(0), "{}", stderr(&reviewed));
    let log = stdout(&srl(&["log", "--json", "--dir", d]));
    for args in [
        &["reset", "--dryrun"][..],
        &["reset", "in:fish", "--dry_run"],
        &["accept", "--dryrun"],
        &["accept", "in:fish", "--json"],
        &["suspend", "--reasn", "too long", "in:fish"],
        &["suspend", "in:fish", "--reason", "--dryrun"],
        &["unsuspend", "--dryrun"],
        &["find", "--jsonn"],
        &["next", "--jsonn"],
        &["stats", "--jsonn"],
        &["log", "--jsonn"],
    ] {
        let output = srl(&[args, &["--dir", d]].concat());
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout(&output), "", "{args:?}");
        assert!(
            stderr(&output).contains("unexpected argument"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(read(&tmp, "kanji/fish.jsonl"), FISH);
    assert_eq!(stdout(&srl(&["log", "--json", "--dir", d])), log);
}

#[test]
fn text_that_starts_with_dashes_is_searched_for_in_quotes() {
    let tmp = store(&[(
        "a.jsonl",
        "{\"id\":\"flag01\",\"Q\":\"Use --verbose\",\"A\":\"a\"}\n{\"id\":\"none01\",\"Q\":\"Plain\",\"A\":\"b\"}\n",
    )]);
    let d = dir(&tmp);
    let quoted = srl(&["find", "\"--verbose\"", "--dir", d]);
    assert_eq!(lines(&quoted), ["flag01  a.jsonl  Use --verbose"]);
    // After `--` it is a term, and so a negation: `-` and the text `-verbose`.
    let negated = srl(&["find", "--dir", d, "--", "--verbose"]);
    assert_eq!(lines(&negated), ["none01  a.jsonl  Plain"]);
    let refused = srl(&["find", "--verbose", "--dir", d]);
    assert_eq!(refused.status.code(), Some(2));
}

#[test]
fn a_broken_log_line_is_reported_and_skipped() {
    let tmp = japanese();
    let d = dir(&tmp);
    record(d, &next_card(d, &[]), 3);
    let log = tmp.path().join(".srl").join("log");
    let month = fs::read_dir(&log)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .unwrap();
    let text = fs::read_to_string(&month).unwrap();
    fs::write(&month, format!("{text}not an event\n")).unwrap();
    let output = srl(&["find", "is:young", "--dir", d]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        stderr(&output).contains("skipped line 2"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn stats_counts_cards_reviews_and_retention() {
    let tmp = japanese();
    let d = dir(&tmp);
    record(d, &next_card(d, &[]), 3);
    let output = srl(&["stats", "--dir", d]);
    assert_eq!(
        stdout(&output),
        "cards  5\nnew  4\ndue  0\nyoung  1\nmature  0\nleech  0\nreviews today  1\nnew today  1\nagain today  0\nretention  -\n"
    );
    let json = json_lines(&srl(&["stats", "in:fish", "--json", "--dir", d]));
    assert_eq!(json[0]["cards"], 2);
    assert_eq!(json[0]["days"], serde_json::Value::Null);
}

#[test]
fn config_prints_every_key_in_use_with_the_defaults_filled_in() {
    let tmp = store(&[
        (
            "a.jsonl",
            "{\"id\": \"aaa1\", \"Q\": \"q\", \"A\": \"a\"}\n",
        ),
        (".srl/config.toml", "[schedule]\nnew_per_day = 3\n"),
    ]);
    let d = dir(&tmp);
    let json = json_lines(&srl(&["config", "--json", "--dir", d]));
    let schedule = &json[0]["schedule"];
    assert_eq!(schedule["new_per_day"], 3);
    assert_eq!(schedule["desired_retention"], 0.9);
    assert_eq!(schedule["day_starts_at"], 4);
    // Without weights, FSRS's default weights, as they read.
    assert_eq!(schedule["weights"].as_array().unwrap().len(), 21);
    assert_eq!(schedule["weights"][0], 0.212);
    assert_eq!(json[0]["sources"]["items"]["driver"], "filesystem");
    assert_eq!(json[0]["kind_programs"]["card_timeout"], 60);
    // The TOML it prints is a configuration that gives the same.
    let text = srl(&["config", "--dir", d]);
    assert_eq!(text.status.code(), Some(0), "{}", stderr(&text));
    assert!(stdout(&text).contains("[schedule]\ndesired_retention = 0.9\n"));
    write(&tmp, ".srl/config.toml", &stdout(&text));
    assert_eq!(json_lines(&srl(&["config", "--json", "--dir", d])), json);
    write(&tmp, ".srl/config.toml", "[schedule]\nnew_per_dya = 3\n");
    assert_eq!(srl(&["config", "--dir", d]).status.code(), Some(2));
}

#[test]
fn config_gives_the_21_weights_fsrs_uses_for_those_of_an_older_fsrs() {
    let weights = |count: usize| {
        let listed = (1..=count)
            .map(|n| format!("{n}.0"))
            .collect::<Vec<_>>()
            .join(", ");
        let tmp = store(&[(
            ".srl/config.toml",
            &format!("[schedule]\nweights = [{listed}]\n"),
        )]);
        let output = srl(&["config", "--json", "--dir", dir(&tmp)]);
        (output.status.code(), stdout(&output), stderr(&output))
    };
    let weights_of = |text: &str| -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(text).unwrap()["schedule"]["weights"].clone()
    };
    // 21 as they are.
    let (code, out, _) = weights(21);
    assert_eq!(code, Some(0));
    assert_eq!(weights_of(&out)[20], 21.0);
    // FSRS-5's 19, then 0 and its decay.
    let (code, out, _) = weights(19);
    assert_eq!(code, Some(0));
    let used = weights_of(&out);
    assert_eq!(used.as_array().unwrap().len(), 21);
    assert_eq!(
        (used[18].clone(), used[19].clone(), used[20].clone()),
        (19.0.into(), 0.0.into(), 0.5.into())
    );
    // FSRS-4.5's 17, with w4 and w6 changed as FSRS-6 reads them.
    let (code, out, _) = weights(17);
    assert_eq!(code, Some(0));
    let used = weights_of(&out);
    assert_eq!(used.as_array().unwrap().len(), 21);
    assert_eq!(used[4], 5.0 + 2.0 * 6.0);
    assert_eq!(used[6], 7.5);
    // Any other count is refused, as when scheduling.
    let (code, _, err) = weights(5);
    assert_eq!(code, Some(2));
    assert!(err.contains("the weights are not valid"), "{err}");
}

#[test]
fn a_source_program_s_config_keeps_its_own_keys() {
    let tmp = store(&[(
        ".srl/config.toml",
        "[sources.db]\nprogram = [\"db-source\", \"--fast\"]\ntable = \"cards\"\n",
    )]);
    let json = json_lines(&srl(&["config", "--json", "--dir", dir(&tmp)]));
    assert_eq!(
        json[0]["sources"],
        serde_json::json!({"db": {"program": ["db-source", "--fast"], "table": "cards"}})
    );
}

#[test]
fn stats_counts_the_reviews_of_each_recent_study_day() {
    let tmp = japanese();
    let d = dir(&tmp);
    let reviewed = srl_at(
        "2026-01-04T09:00:00Z",
        &["review", "x7k2m9", "--rating", "1", "--dir", d],
    );
    assert_eq!(reviewed.status.code(), Some(0), "{}", stderr(&reviewed));
    let now = "2026-01-06T09:00:00Z";
    let output = srl_at(now, &["stats", "--days", "3", "--dir", d]);
    assert!(
        stdout(&output).ends_with(
            "retention  -\n2026-01-04  reviews 1  new 1  again 1\n\
             2026-01-05  reviews 0  new 0  again 0\n2026-01-06  reviews 0  new 0  again 0\n"
        ),
        "{}",
        stdout(&output)
    );
    let json = json_lines(&srl_at(
        now,
        &["stats", "--days", "2", "--json", "--dir", d],
    ));
    assert_eq!(
        json[0]["days"],
        serde_json::json!([
            {"day": "2026-01-05", "reviews": 0, "new": 0, "again": 0},
            {"day": "2026-01-06", "reviews": 0, "new": 0, "again": 0},
        ])
    );
    let zero = srl(&["stats", "--days", "0", "--dir", d]);
    assert_eq!(zero.status.code(), Some(2));
}

#[test]
fn orphans_are_reported() {
    let tmp = japanese();
    let d = dir(&tmp);
    record(d, &next_card(d, &[]), 3);
    // The question gets its first cloze deletion: x7k2m9 becomes x7k2m9.1.
    let text = read(&tmp, "japanese/grammar/wo.jsonl").replace(
        "\"Q\":\"What does 〜をものともせず mean?\"",
        "\"Q\":\"What does 〜を{{c1::ものともせず}} mean?\"",
    );
    write(&tmp, "japanese/grammar/wo.jsonl", &text);
    let check = srl(&["check", "--dir", d]);
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stderr(&check),
        "srl: x7k2m9 has reviews but no card; its history stays in the log\n"
    );
}

#[test]
fn items_move_to_a_collection_that_exists_keeping_their_cards() {
    let tmp = japanese();
    let d = dir(&tmp);
    let reviewed = srl(&["review", "x7k2m9", "--rating", "3", "--dir", d]);
    assert_eq!(reviewed.status.code(), Some(0), "{}", stderr(&reviewed));
    let before = stdout(&srl(&["find", "id:x7k2m9", "--json", "--dir", d]));
    let dry = srl(&[
        "move",
        "x7k2m9",
        "kanji/fish.jsonl",
        "--dry-run",
        "--dir",
        d,
    ]);
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    assert_eq!(stdout(&dry), "x7k2m9\n");
    assert_eq!(read(&tmp, "japanese/grammar/wo.jsonl"), GRAMMAR);
    let moved = srl(&["move", "x7k2m9", "kanji/fish.jsonl", "--dir", d]);
    assert_eq!(moved.status.code(), Some(0), "{}", stderr(&moved));
    assert_eq!(read(&tmp, "japanese/grammar/wo.jsonl"), line(GRAMMAR, 1));
    assert_eq!(
        read(&tmp, "kanji/fish.jsonl"),
        format!("{FISH}{}", line(GRAMMAR, 0))
    );
    let after = stdout(&srl(&["find", "id:x7k2m9", "--json", "--dir", d]));
    assert_eq!(
        after,
        before.replace("japanese/grammar/wo.jsonl", "kanji/fish.jsonl")
    );
    // Nothing to move: exit 1.
    let again = srl(&["move", "x7k2m9", "kanji/fish.jsonl", "--dir", d]);
    assert_eq!(again.status.code(), Some(1), "{}", stderr(&again));
    for (args, message) in [
        (
            ["move", "x7k2m9", "kanji/new.jsonl"],
            "cannot move to kanji/new.jsonl: no collection has this name",
        ),
        (
            ["move", "zzz999", "kanji/fish.jsonl"],
            "no item has the ID zzz999",
        ),
        (
            ["move", "k3m9q1.1", "kanji/fish.jsonl"],
            "is not an item ID",
        ),
    ] {
        let refused = srl(&[args[0], args[1], args[2], "--dir", d]);
        assert_eq!(refused.status.code(), Some(2));
        assert!(stderr(&refused).contains(message), "{}", stderr(&refused));
    }
    assert!(!tmp.path().join("kanji/new.jsonl").exists());
}

#[test]
fn an_item_xml_cannot_hold_is_not_moved_there() {
    let tmp = store(&[
        (
            "a.jsonl",
            "{\"id\":\"aaa1\",\"Q\":\"one\\r\\ntwo\",\"A\":\"a\"}\n",
        ),
        ("b.xml", "<items>\n</items>\n"),
    ]);
    let d = dir(&tmp);
    let refused = srl(&["move", "aaa1", "b.xml", "--dir", d]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("cannot move to b.xml: aaa1: "),
        "{}",
        stderr(&refused)
    );
    assert_eq!(read(&tmp, "b.xml"), "<items>\n</items>\n");
    assert!(read(&tmp, "a.jsonl").contains("aaa1"));
}

#[test]
fn excluded_files_and_dot_folders_are_not_read() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "templates/t.jsonl", "broken\n");
    write(&tmp, ".obsidian/x.jsonl", "broken\n");
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(2));
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\nexclude = [\"templates/**\"]\n",
    );
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(0));
}

#[test]
fn collections_lists_every_collection_without_reading_it() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "prose.md", "Study material, no collection.\n");
    write(&tmp, "broken.jsonl", "broken\n");
    write(&tmp, "plain.txt", "Not a collection.\n");
    write(&tmp, ".obsidian/x.jsonl", "Not a collection.\n");
    write(&tmp, "templates/t.jsonl", "Excluded.\n");
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\nexclude = [\"templates/**\"]\n",
    );
    let output = srl(&["collections", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        lines(&output),
        [
            "broken.jsonl",
            "japanese/grammar/wo.jsonl",
            "kanji/fish.jsonl"
        ]
    );
    let output = srl(&["collections", "--json", "--dir", d]);
    assert_eq!(
        json_lines(&output)[1],
        serde_json::json!({"collection": "japanese/grammar/wo.jsonl", "source": "items",
            "in": ["japanese", "grammar", "wo.jsonl", "wo"]})
    );
    let empty = store(&[]);
    assert_eq!(
        srl(&["collections", "--dir", dir(&empty)]).status.code(),
        Some(1)
    );
}

#[test]
fn kinds_describes_qa_without_reading_any_item() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "broken.jsonl", "broken\n");
    let output = srl(&["kinds", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let lines = lines(&output);
    assert!(lines[0].starts_with("qa  "), "{lines:?}");
    assert!(lines[1].starts_with("  Q (Question)  "), "{lines:?}");
    assert!(lines[2].starts_with("  A (Answer)  "), "{lines:?}");
    let output = srl(&["kinds", "--json", "--dir", d]);
    let kinds = json_lines(&output);
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0]["name"], "qa");
    assert_eq!(kinds[0]["fields"][0]["name"], "Q");
    assert_eq!(kinds[0]["fields"][0]["label"], "Question");
    assert_eq!(kinds[0]["fields"][1]["label"], "Answer");
}

const EXTRA: &str = "{\"id\": \"ext001\", \"Q\": \"From another folder?\", \"A\": \"Yes.\"}\n";

#[test]
fn only_jsonl_files_are_collections_by_default() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "plain.txt", "broken\n");
    write(&tmp, "page.html", "broken\n");
    write(&tmp, "data.json", "broken\n");
    let output = srl(&["find", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(!stdout(&output).contains("plain.txt"));
}

#[test]
fn a_file_include_matches_in_a_format_srl_doesnt_read_is_an_error() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "kanji/extra.txt", EXTRA);
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"**/*.jsonl\", \"**/*.txt\"]\n",
    );
    let output = srl(&["find", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("kanji/extra.txt: srl reads collections in the formats"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn include_replaces_the_default_rather_than_adding_to_it() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "cards/extra.jsonl", EXTRA);
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"cards/*.jsonl\"]\n",
    );
    let output = srl(&["find", "--json", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let cards = json_lines(&output);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["collection"], "cards/extra.jsonl");
    // in: drops the extension like any other.
    assert_eq!(lines(&srl(&["find", "in:extra", "--dir", d])).len(), 1);
}

#[test]
fn exclude_wins_over_include() {
    let tmp = japanese();
    let d = dir(&tmp);
    write(&tmp, "drafts/broken.jsonl", "broken\n");
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(2));
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"**/*.jsonl\"]\nexclude = [\"drafts/**\"]\n",
    );
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(0));
}

#[test]
fn an_invalid_include_glob_is_a_configuration_error() {
    let tmp = japanese();
    let d = dir(&tmp);
    for (config, key) in [
        (
            "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"[\"]\n",
            "items.include",
        ),
        ("[context]\nexclude = [\"[\"]\n", "context.exclude"),
    ] {
        write(&tmp, ".srl/config.toml", config);
        let output = srl(&["find", "--dir", d]);
        assert_eq!(output.status.code(), Some(2));
        assert!(stderr(&output).contains(key), "{}", stderr(&output));
        assert_eq!(output.stdout, b"");
    }
}

#[test]
fn unknown_drivers_and_keys_are_configuration_errors() {
    let tmp = japanese();
    let d = dir(&tmp);
    for (config, expected) in [
        (
            "[sources.items]\ndriver = \"org\"\n",
            "unknown driver `org`",
        ),
        (
            "[sources.items]\ndriver = \"filesystem\"\ndatabase = \"db.json\"\n",
            "database",
        ),
    ] {
        write(&tmp, ".srl/config.toml", config);
        let output = srl(&["find", "--dir", d]);
        assert_eq!(output.status.code(), Some(2), "{config}");
        assert!(
            stderr(&output).contains(expected),
            "{config}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn create_takes_paths_that_include_matches_and_exclude_does_not() {
    let tmp = japanese();
    let d = dir(&tmp);
    let item = "{\"Q\": \"q\", \"A\": \"a\"}\n";

    let output = srl(&["create", "new.txt", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("`include`"), "{}", stderr(&output));
    assert!(!tmp.path().join("new.txt").exists());

    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\nexclude = [\"drafts/**\"]\n",
    );
    let output = srl(&["create", "drafts/a.jsonl", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("`exclude`"), "{}", stderr(&output));
    assert!(!tmp.path().join("drafts").exists());

    create(&tmp, "new.jsonl");
    let output = srl_with_input(&["add", "new.jsonl", "--stdin", "--dir", d], item);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let id = stdout(&output).trim().to_owned();
    assert!(read(&tmp, "new.jsonl").starts_with(&format!("{{\"id\":\"{id}\"")));
    assert_eq!(lines(&srl(&["find", "in:new", "--dir", d])).len(), 1);

    // A path include matches is refused in a format srl doesn't write.
    let other = store(&[]);
    write(
        &other,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"cards/**\"]\n",
    );
    let output = srl(&["create", "cards/a.md", "--dir", dir(&other)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("extension"), "{}", stderr(&output));
}

/// What every command that reads memories prints: standard output,
/// standard error and the exit code of each.
fn snapshot(d: &str) -> Vec<(String, String, Option<i32>)> {
    let commands: [&[&str]; 7] = [
        &["find"],
        &["find", "is:due"],
        &["find", "is:new", "-in:none"],
        &["next", "--json"],
        &["stats", "--json"],
        &["log", "--json"],
        &["log", "is:young"],
    ];
    commands
        .iter()
        .map(|args| {
            let output = srl(&[*args, &["--dir", d]].concat());
            (stdout(&output), stderr(&output), output.status.code())
        })
        .collect()
}

#[test]
fn the_index_cache_never_changes_what_commands_print() {
    let tmp = japanese();
    let d = dir(&tmp);
    let cache = tmp.path().join(".srl").join("cache");
    srl(&["review", "x7k2m9", "--rating", "3", "--dir", d]);
    let log = tmp.path().join(".srl").join("log");
    let month = fs::read_dir(&log)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .unwrap();
    let text = fs::read_to_string(&month).unwrap();
    fs::write(&month, format!("{text}not an event\n")).unwrap();

    // Built by the first command, then used.
    let built = snapshot(d);
    assert!(cache.join("index.sqlite").is_file());
    assert!(built[4].1.contains("skipped line"), "{}", built[4].1);
    assert_eq!(snapshot(d), built);

    // Deleting the cache loses nothing, and the log's problems are still
    // reported.
    fs::remove_dir_all(&cache).unwrap();
    assert_eq!(snapshot(d), built);

    // Changes to the log show up as they would without a cache.
    srl(&["review", "k3m9q1.1", "--rating", "1", "--dir", d]);
    srl(&["review", "x7k2m9", "--rating", "4", "--dir", d]);
    srl(&["suspend", "id:tuna01", "--dir", d]);
    let cached = snapshot(d);
    fs::remove_dir_all(&cache).unwrap();
    assert_eq!(snapshot(d), cached);
    assert_ne!(cached, built);

    // A damaged cache is rebuilt and reported.
    fs::write(cache.join("index.sqlite"), "garbage ".repeat(100)).unwrap();
    let found = srl(&["find", "--dir", d]);
    assert!(stderr(&found).contains("rebuilt"), "{}", stderr(&found));
    assert_eq!(stdout(&found), cached[0].0);
    assert_eq!(snapshot(d), cached);

    // A cache that can't be used is reported, and the log is read directly.
    fs::remove_dir_all(&cache).unwrap();
    fs::write(&cache, "not a folder").unwrap();
    let found = srl(&["find", "--dir", d]);
    assert!(
        stderr(&found).contains("cannot use the index cache"),
        "{}",
        stderr(&found)
    );
    assert_eq!(stdout(&found), cached[0].0);
    let next = srl(&["next", "--json", "--dir", d]);
    assert_eq!(stdout(&next), cached[3].0);
}

#[test]
fn concurrent_srl_processes_share_the_log_and_the_cache() {
    let tmp = japanese();
    let d = dir(&tmp);
    let spawn = |args: &[&str]| {
        srl_command()
            .args(args)
            .args(["--dir", d])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let children = (0..10)
        .flat_map(|round| {
            let card = if round % 2 == 0 { "x7k2m9" } else { "tuna01" };
            [
                spawn(&["review", card, "--rating", "3"]),
                spawn(&["next", "--json"]),
                spawn(&["stats", "--json"]),
            ]
        })
        .collect::<Vec<_>>();
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert!(
            matches!(output.status.code(), Some(0 | 1)),
            "{}",
            stderr(&output)
        );
        assert_eq!(stderr(&output), "");
    }
    assert!(tmp.path().join(".srl").join("log").join(".lock").is_file());
    let events = json_lines(&srl(&["log", "--json", "--dir", d]));
    assert_eq!(events.len(), 10);
    let cached = snapshot(d);
    fs::remove_dir_all(tmp.path().join(".srl").join("cache")).unwrap();
    assert_eq!(snapshot(d), cached);
}

#[test]
fn the_store_is_found_from_anywhere_under_it() {
    let tmp = japanese();
    fs::create_dir_all(tmp.path().join("deep").join("er")).unwrap();
    let cwd = tmp.path().join("deep").join("er");
    let output = srl_command()
        .args(["find", "in:fish"])
        .current_dir(&cwd)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(lines(&output).len(), 2);
    assert!(Path::new(&cwd).is_dir());
}

/// A store whose kind `fake` is the test kind program of
/// `crates/srl-test-kind`, which `cargo test --workspace` builds next to
/// `srl`, with `files`.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn store_with_kind(files: &[(&str, &str)]) -> TempDir {
    let program = Path::new(env!("CARGO_BIN_EXE_srl"))
        .with_file_name(format!("srl-test-kind{}", std::env::consts::EXE_SUFFIX));
    assert!(
        program.exists(),
        "{} isn't built; run `cargo test --workspace`",
        program.display()
    );
    let tmp = store(files);
    write(
        &tmp,
        ".srl/config.toml",
        &format!("[kinds]\nfake = ['{}']\n", program.to_str().unwrap()),
    );
    tmp
}

#[test]
fn cards_of_a_kind_program_in_their_own_groups_are_not_siblings() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"GROUPS\": \"a|b c\"}\n",
    )]);
    let d = dir(&tmp);
    let first = next_card(d, &[]);
    assert_eq!(
        (&first["id"], &first["prompt"], &first["prompt_revealed"]),
        (&"abc.a".into(), &"a?".into(), &"a!".into())
    );
    assert_eq!(first["kind"], "fake");
    record(d, &first, 3);
    let second = next_card(d, &[]);
    assert_eq!(second["id"], "abc.b");
    record(d, &second, 3);
    // abc.c waits for tomorrow: its sibling abc.b was reviewed today.
    assert_eq!(srl(&["next", "--dir", d]).status.code(), Some(1));
}

#[test]
fn a_kind_program_gets_the_file_see_names_and_its_text() {
    let tmp = store_with_kind(&[
        ("a.md", "# A\n"),
        (
            "a.jsonl",
            "{\"id\": \"abc\", \"kind\": \"fake\", \"see\": \"a.md\", \"GROUPS\": \"a\"}\n",
        ),
    ]);
    let output = srl(&["cards", "abc.a", "--json", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let answer = json_lines(&output)[0]["answer"].clone();
    assert!(
        answer
            .as_str()
            .unwrap()
            .contains("context \"# A\\n\" (\"a.md\")"),
        "{answer}"
    );
}

#[test]
fn kind_selects_items_by_their_kind() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"GROUPS\": \"a|b\"}\n{\"id\": \"def\", \"Q\": \"q\", \"A\": \"a\"}\n",
    )]);
    let d = dir(&tmp);
    let ids = |selector: &[&str]| -> Vec<String> {
        let output = srl(&[&["find", "--dir", d], selector].concat());
        lines(&output)
            .iter()
            .map(|line| line.split("  ").next().unwrap_or_default().to_owned())
            .collect()
    };
    assert_eq!(ids(&[]), ["abc.a", "abc.b", "def"]);
    assert_eq!(ids(&["kind:fake"]), ["abc.a", "abc.b"]);
    assert_eq!(ids(&["kind:qa"]), ["def"]);
    assert_eq!(ids(&["-kind:fake"]), ["def"]);
    let output = srl(&["find", "kind:nope", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("there is no kind `nope`"));
}

/// A store whose one card is made by a test kind program that starts a
/// process appending to `ticks` in the store's folder, then waits a minute.
fn store_with_ticking_kind() -> TempDir {
    store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"SPAWN_MAKE\": \"ticks\", \"SLEEP_MAKE\": \"60\"}\n",
    )])
}

/// Waits until `ticks` exists: the process the kind program starts is
/// running.
#[cfg(unix)]
fn wait_for_ticks(ticks: &Path) {
    let start = std::time::Instant::now();
    while !ticks.exists() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "no process started"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Whether `ticks` is still growing: the process appending to it runs.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn still_ticking(ticks: &Path) -> bool {
    let before = fs::metadata(ticks).unwrap().len();
    std::thread::sleep(std::time::Duration::from_millis(300));
    fs::metadata(ticks).unwrap().len() != before
}

#[test]
fn a_kind_program_out_of_time_is_stopped_with_what_it_started() {
    let tmp = store_with_ticking_kind();
    let config = fs::read_to_string(tmp.path().join(".srl/config.toml")).unwrap();
    write(
        &tmp,
        ".srl/config.toml",
        &format!("{config}\n[kind_programs]\ncard_timeout = 1\n"),
    );
    let output = srl(&["next", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("took longer than 1 seconds"),
        "{}",
        stderr(&output)
    );
    assert!(!still_ticking(&tmp.path().join("ticks")));
}

#[cfg(unix)]
#[test]
fn srl_stopped_by_a_signal_stops_its_kind_program_with_what_it_started() {
    use rustix::process::{Pid, Signal, kill_process};
    use std::os::unix::process::ExitStatusExt as _;
    let tmp = store_with_ticking_kind();
    let ticks = tmp.path().join("ticks");
    let mut child = srl_command()
        .args(["next", "--dir", dir(&tmp)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for_ticks(&ticks);
    kill_process(Pid::from_child(&child), Signal::TERM).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(Signal::TERM.as_raw()));
    assert!(!still_ticking(&ticks));
}

#[test]
fn next_fails_if_its_kind_program_fails_to_make_the_card() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"GROUPS\": \"a|b\", \"FAIL_MAKE\": \"a\"}\n",
    )]);
    let d = dir(&tmp);
    // The same failure every time, and abc.b is never tried in its place.
    for _ in 0..2 {
        let output = srl(&["next", "--json", "--dir", d]);
        assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
        assert_eq!(output.stdout, b"");
        assert!(
            stderr(&output).contains("cannot make the card abc.a (fix what failed, or set the card aside with `srl suspend abc.a`): the program of kind fake couldn't make it: card a fails on purpose"),
            "{}",
            stderr(&output)
        );
    }
    // Suspending it is how to get past it.
    assert_eq!(
        srl(&["suspend", "id:abc.a", "--dir", d]).status.code(),
        Some(0)
    );
    let output = srl(&["next", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(lines(&output)[0], "abc.b");
}

#[test]
fn cards_fails_at_once_if_a_kind_program_fails() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"GROUPS\": \"a|b\", \"FAIL_MAKE\": \"b\"}\n",
    )]);
    let d = dir(&tmp);
    let output = srl(&["cards", "abc", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    assert!(stderr(&output).contains("cannot make the card abc.b"));
    let output = srl(&["cards", "abc.a", "--json", "--dir", d]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(json_lines(&output)[0]["prompt"], "a?");
}

#[test]
fn an_item_validate_rejects_is_reported_like_any_error_in_a_source() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        r#"{"id": "abc", "kind": "fake", "ERRORS": "{\"errors\": [{\"field\": \"VERB\", \"message\": \"is missing\"}]}"}
"#,
    )]);
    let output = srl(&["check", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("a.jsonl: item abc: VERB: is missing"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_kind_program_that_fails_is_reported_once_and_stops_commands() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"BREAK_GROUPS\": \"on purpose\"}\n{\"id\": \"abd\", \"kind\": \"fake\", \"X\": \"y\"}\n",
    )]);
    let d = dir(&tmp);
    let output = srl(&["check", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output).lines().next().unwrap(),
        "srl: the program of kind fake failed: on purpose; no item of kind fake can be read until \
         the program works"
    );
    assert_eq!(srl(&["find", "--dir", d]).status.code(), Some(2));
}

#[test]
fn kind_answers_are_kept_until_check_asks_again_or_the_cache_is_deleted() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"abc\", \"kind\": \"fake\", \"GROUPS\": \"a b\", \"LOG\": \"calls.log\"}\n",
    )]);
    let d = dir(&tmp);
    let calls_after = |args: &[&str]| {
        write(&tmp, "calls.log", "");
        let output = srl(&[args, &["--dir", d]].concat());
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        read(&tmp, "calls.log")
    };
    assert_eq!(calls_after(&["find"]), "validate 1\ngroups 1\n");
    assert_eq!(calls_after(&["find"]), "");
    // srl check asks kind programs about every item.
    assert_eq!(calls_after(&["check"]), "validate 1\ngroups 1\n");
    assert_eq!(calls_after(&["find"]), "");
    // Deleting the cache forgets the answers; the next command asks again.
    fs::remove_dir_all(tmp.path().join(".srl").join("cache")).unwrap();
    assert_eq!(calls_after(&["find"]), "validate 1\ngroups 1\n");
}

#[test]
fn add_checks_every_new_item_at_once_and_names_the_line_at_fault() {
    let tmp = store_with_kind(&[]);
    let d = dir(&tmp);
    let input = "{\"kind\": \"fake\", \"X\": \"a\", \"LOG\": \"calls.log\"}\n\n{\"kind\": \"fake\", \"GROUPS\": \"a b\", \"LOG\": \"calls.log\"}\n{\"kind\": \"fake\", \"INVALID\": \"no good\"}\n";
    create(&tmp, "new.jsonl");
    let output = srl_with_input(
        &["add", "new.jsonl", "--stdin", "--dry-run", "--dir", d],
        input,
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("line 4 of standard input is not a valid item: no good"),
        "{}",
        stderr(&output)
    );
    assert_eq!(read(&tmp, "calls.log"), "validate 3\ngroups 2\n");
}

#[test]
fn edit_checks_every_new_item_at_once_and_names_the_line_at_fault() {
    let tmp = store_with_kind(&[(
        "a.jsonl",
        "{\"id\": \"aaa1\", \"kind\": \"fake\", \"X\": \"a\"}\n{\"id\": \"aaa2\", \"kind\": \"fake\", \"X\": \"b\"}\n{\"id\": \"aaa3\", \"kind\": \"fake\", \"X\": \"c\"}\n",
    )]);
    let d = dir(&tmp);
    let before = read(&tmp, "a.jsonl");
    let input = "{\"id\": \"aaa1\", \"kind\": \"fake\", \"X\": \"a\", \"LOG\": \"calls.log\"}\n\n{\"id\": \"aaa2\", \"kind\": \"fake\", \"GROUPS\": \"a b\", \"LOG\": \"calls.log\"}\n{\"id\": \"aaa3\", \"kind\": \"fake\", \"INVALID\": \"no good\"}\n";
    let output = srl_with_input(&["edit", "--stdin", "--dir", d], input);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("line 4 of standard input is not a valid item: no good"),
        "{}",
        stderr(&output)
    );
    assert_eq!(read(&tmp, "calls.log"), "validate 3\ngroups 2\n");
    assert_eq!(read(&tmp, "a.jsonl"), before);
}

/// Runs `srl` as if it were `now`, in UTC.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn srl_at(now: &str, args: &[&str]) -> Output {
    srl_command()
        .args(args)
        .env("SRL_NOW", now)
        .env("TZ", "UTC")
        .output()
        .unwrap()
}

#[test]
fn srl_now_is_the_time_of_reviews_and_of_the_study_day() {
    let tmp = japanese();
    let d = dir(&tmp);
    let day = "2026-01-05T09:00:00Z";
    let reviewed = srl_at(day, &["review", "tuna01", "--rating", "3", "--dir", d]);
    assert_eq!(reviewed.status.code(), Some(0), "{}", stderr(&reviewed));
    let log = json_lines(&srl(&["log", "--json", "--dir", d]));
    assert_eq!(log[0]["t"], "2026-01-05T09:00:00+00:00");
    let today = srl_at(day, &["next", "id:tuna01", "--dir", d]);
    assert_eq!(today.status.code(), Some(1), "{}", stderr(&today));
    let next_year = srl_at("2027-01-05T09:00:00Z", &["next", "id:tuna01", "--dir", d]);
    assert_eq!(next_year.status.code(), Some(0), "{}", stderr(&next_year));
}

#[test]
fn srl_seed_makes_new_ids_repeatable() {
    let ids = || {
        let tmp = store(&[]);
        create(&tmp, "n.jsonl");
        let mut child = srl_command()
            .args(["add", "n.jsonl", "--stdin", "--dir", dir(&tmp)])
            .env("SRL_SEED", "7")
            .env("SRL_NOW", "2026-01-05T09:00:00Z")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"{\"Q\": \"a\", \"A\": \"b\"}\n{\"Q\": \"c\", \"A\": \"d\"}\n")
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        read(&tmp, "n.jsonl")
    };
    let first = ids();
    assert!(first.contains("\"id\""), "{first}");
    assert_eq!(ids(), first);
}

#[test]
fn invalid_srl_now_and_srl_seed_exit_with_2_and_explain() {
    let tmp = japanese();
    let d = dir(&tmp);
    let now = srl_at("yesterday", &["next", "--dir", d]);
    assert_eq!(now.status.code(), Some(2));
    assert!(stderr(&now).contains("SRL_NOW"), "{}", stderr(&now));
    let seed = srl_command()
        .args(["next", "--dir", d])
        .env("SRL_SEED", "-1")
        .output()
        .unwrap();
    assert_eq!(seed.status.code(), Some(2));
    assert!(stderr(&seed).contains("SRL_SEED"), "{}", stderr(&seed));
}

#[test]
fn sources_read_their_collections_each_with_its_driver() {
    let tmp = store(&[
        ("japanese/wo.md", "Prose.\n"),
        (
            "japanese/wo.jsonl",
            "{\"id\": \"aaa1\", \"see\": \"japanese/wo.md\", \"Q\": \"q\", \"A\": \"a\"}\n",
        ),
        (
            "vocab/words.jsonl",
            "{\"id\": \"bbb1\", \"see\": \"japanese/wo.md\", \"Q\": \"q\", \"A\": \"a\"}\n",
        ),
    ]);
    let d = dir(&tmp);
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"japanese/**/*.jsonl\"]\n\n[sources.vocab]\ndriver = \"filesystem\"\ninclude = [\"vocab/**/*.jsonl\"]\n",
    );
    let collections = srl(&["collections", "--json", "--dir", d]);
    assert_eq!(
        json_lines(&collections),
        [
            serde_json::json!({"collection": "japanese/wo.jsonl", "source": "items",
                "in": ["japanese", "wo.jsonl", "wo"]}),
            serde_json::json!({"collection": "vocab/words.jsonl", "source": "vocab",
                "in": ["vocab", "words.jsonl", "words"]}),
        ]
    );
    let found = srl(&["find", "--dir", d]);
    assert_eq!(found.status.code(), Some(0), "{}", stderr(&found));
    assert!(lines(&found)[1].starts_with("bbb1  vocab/words.jsonl  "));
    // Study material is the same for every source.
    let shown = srl(&["show", "bbb1", "--json", "--dir", d]);
    let shown = &json_lines(&shown)[0];
    assert_eq!(shown["source"], "vocab");
    assert_eq!(shown["context"], "Prose.\n");
    let item = "{\"Q\": \"r\", \"A\": \"b\"}";
    let created = srl(&["create", "vocab/new.jsonl", "--dir", d]);
    assert_eq!(stdout(&created), "vocab/new.jsonl  vocab\n");
    let added = srl_with_input(&["add", "vocab/new.jsonl", "--stdin", "--dir", d], item);
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    assert!(read(&tmp, "vocab/new.jsonl").contains("\"Q\":\"r\""));
    let found = srl(&["find", "source:vocab", "--dir", d]);
    assert_eq!(lines(&found).len(), 2, "{}", stderr(&found));
    let sources = srl(&["sources", "--json", "--dir", d]);
    let sources = json_lines(&sources);
    assert_eq!(sources[1]["name"], "vocab");
    assert_eq!(sources[1]["driver"], "filesystem");
    assert_eq!(
        sources[1]["settings"],
        serde_json::json!({"include": ["vocab/**/*.jsonl"]})
    );
}

#[test]
fn sources_show_the_settings_each_source_gives() {
    let tmp = store_with_program(
        &[],
        WORDS,
        "creates = [\"vocab/*\"]\n\n[sources.items]\ndriver = \"filesystem\"\nexclude = [\"templates/**\"]\n",
    );
    let d = dir(&tmp);
    let sources = srl(&["sources", "--dir", d]);
    assert_eq!(sources.status.code(), Some(0), "{}", stderr(&sources));
    let shown = stdout(&sources);
    assert!(
        shown.contains(
            "  driver  filesystem\n  include  **/*.jsonl **/*.xml\n  exclude  templates/**\n"
        ),
        "{shown}"
    );
    assert!(
        shown.ends_with("  driver  program\n  data  vocab.json\n  creates  vocab/*\n"),
        "{shown}"
    );
    let sources = srl(&["sources", "--json", "--dir", d]);
    let sources = json_lines(&sources);
    assert_eq!(
        sources[0]["settings"],
        serde_json::json!({"include": ["**/*.jsonl", "**/*.xml"], "exclude": ["templates/**"]})
    );
    assert_eq!(sources[1]["driver"], "program");
    assert_eq!(
        sources[1]["settings"],
        serde_json::json!({"data": "vocab.json", "creates": ["vocab/*"]})
    );
    assert!(sources[1].get("creates").is_none());
}

#[test]
fn a_collection_two_sources_give_is_an_error() {
    let tmp = store(&[(
        "a.jsonl",
        "{\"id\": \"aaa1\", \"Q\": \"q\", \"A\": \"a\"}\n",
    )]);
    let d = dir(&tmp);
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\n\n[sources.again]\ndriver = \"filesystem\"\ninclude = [\"a.jsonl\"]\n",
    );
    let output = srl(&["find", "--dir", d]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("a.jsonl: the sources again and items both give it"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn create_makes_a_collection_in_the_one_source_that_accepts_it() {
    let tmp = store(&[]);
    let d = dir(&tmp);
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\nexclude = [\"data/**\"]\n\n[sources.data]\ndriver = \"filesystem\"\ninclude = [\"data/**/*.jsonl\"]\n",
    );
    let add = |collection: &str| srl(&["create", collection, "--dir", d]);
    assert_eq!(stdout(&add("a.jsonl")), "a.jsonl  items\n");
    assert_eq!(stdout(&add("data/b.jsonl")), "data/b.jsonl  data\n");
    let collections = srl(&["collections", "--json", "--dir", d]);
    assert_eq!(json_lines(&collections)[1]["source"], "data");
    // A name no source accepts: each source says why, by its name.
    let refused = add("data/c.xml");
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(
        stderr(&refused),
        "srl: cannot create data/c.xml: no source accepts it (data: its `include` doesn't \
         match the path; items: its `exclude` matches the path); `srl sources` describes each \
         one; nothing was created\n"
    );
    write(
        &tmp,
        ".srl/config.toml",
        "[sources.items]\ndriver = \"filesystem\"\n\n[sources.more]\ndriver = \"filesystem\"\ninclude = [\"more/**/*.jsonl\"]\n",
    );
    let both = add("more/d.jsonl");
    assert_eq!(both.status.code(), Some(2));
    assert!(
        stderr(&both).contains("more than one source accepts it (items, more)"),
        "{}",
        stderr(&both)
    );
}

#[test]
fn creating_a_collection_a_program_and_a_file_source_both_accept_writes_nothing() {
    // The program creates `*`, as it does without `creates`, which a file
    // at the top of the store matches too.
    let tmp = store_with_program(&[], WORDS, "\n[sources.items]\ndriver = \"filesystem\"\n");
    let d = dir(&tmp);
    let add = |collection: &str| srl(&["create", collection, "--dir", d]);
    let both = add("a.jsonl");
    assert_eq!(both.status.code(), Some(2));
    assert!(
        stderr(&both).contains("more than one source accepts it (items, vocab)"),
        "{}",
        stderr(&both)
    );
    assert!(!tmp.path().join("a.jsonl").exists());
    assert_eq!(read(&tmp, "vocab.json"), WORDS);
    // A name only one of them accepts is created in it.
    assert_eq!(stdout(&add("words")), "words  vocab\n");
    assert!(read(&tmp, "vocab.json").contains("\"words\""));
    assert_eq!(stdout(&add("deck/b.jsonl")), "deck/b.jsonl  items\n");
    assert!(tmp.path().join("deck/b.jsonl").exists());
    // A program's new collection is listed, and takes items.
    let item = "{\"Q\": \"q\", \"A\": \"a\"}";
    let added = srl_with_input(&["add", "words", "--stdin", "--dir", d], item);
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    let found = srl(&["find", "collection:words", "--dir", d]);
    assert_eq!(lines(&found).len(), 1);
}

/// A store with `files`, whose one source `vocab` is the test source
/// program of `crates/srl-test-source`, keeping its items in `vocab.json`
/// (holding `data`), logging its calls in `calls.log`, and with the
/// settings `more`.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn store_with_program(files: &[(&str, &str)], data: &str, more: &str) -> TempDir {
    let program = Path::new(env!("CARGO_BIN_EXE_srl"))
        .with_file_name(format!("srl-test-source{}", std::env::consts::EXE_SUFFIX));
    assert!(
        program.exists(),
        "{} isn't built; run `cargo test --workspace`",
        program.display()
    );
    let tmp = store(files);
    write(&tmp, "vocab.json", data);
    write(
        &tmp,
        ".srl/config.toml",
        &format!(
            "[sources.vocab]\nprogram = ['{}']\ndata = \"vocab.json\"\nlog = \"calls.log\"\n{more}",
            program.to_str().unwrap()
        ),
    );
    tmp
}

/// The data of the test source: a collection `vocab/words` with an item
/// that names `lesson.md`, and a draft.
const VOCAB: &str = r#"{"collections": {"vocab/words": {"items": [
  {"id": "dog001", "see": "lesson.md", "Q": "犬", "A": "dog"},
  {"id": "cat001", "draft": true, "Q": "猫", "A": "cat"}]}}}"#;

/// Valid data of the test source: a collection `vocab/words` with two
/// items.
const WORDS: &str = r#"{"collections": {"vocab/words": {"items": [
  {"id": "dog001", "Q": "犬", "A": "dog"},
  {"id": "cat001", "Q": "猫", "A": "cat"}]}}}"#;

/// The calls the test source got, as `CALL LINES`, and forgets them.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn calls(tmp: &TempDir) -> Vec<String> {
    let path = tmp.path().join("calls.log");
    let calls = fs::read_to_string(&path).unwrap_or_default();
    if path.exists() {
        fs::remove_file(path).unwrap();
    }
    calls.lines().map(str::to_owned).collect()
}

#[test]
fn a_source_program_s_items_are_studied_changed_and_shown() {
    let tmp = store_with_program(
        &[("lesson.md", "# Lesson\n\nAnimals.\n")],
        VOCAB,
        "creates = [\"vocab/*\"]\n",
    );
    let d = dir(&tmp);
    let found = srl(&["find", "source:vocab", "--json", "--dir", d]);
    let found = json_lines(&found);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0]["collection"], "vocab/words");
    assert!(found[0].get("file").is_none() && found[0].get("line").is_none());
    // An item of the program names study material, as any item does.
    let shown = &json_lines(&srl(&["show", "dog001", "--json", "--dir", d]))[0];
    assert_eq!(shown["context"], "# Lesson\n\nAnimals.\n");
    // It is shown as an item of any source is.
    let plain = srl(&["show", "cat001", "--no-context", "--dir", d]);
    assert_eq!(
        stdout(&plain),
        "id: cat001\nkind: qa\nsee:\ndraft: true\ncreated:\nQ: 猫\nA: cat\ncollection: vocab/words\nsource: vocab\ncards: cat001\ncontext:\n"
    );
    calls(&tmp);
    let accepted = srl(&["accept", "id:cat001", "--dir", d]);
    assert_eq!(accepted.status.code(), Some(0), "{}", stderr(&accepted));
    // One read and one collections to load, then a read, a write and a
    // read to verify it.
    assert_eq!(
        calls(&tmp),
        ["collections 1", "read 1", "read 1", "write 1", "read 1"]
    );
    let edited = srl_with_input(
        &["edit", "--stdin", "--dir", d],
        "{\"id\": \"cat001\", \"Q\": \"猫\", \"A\": \"a cat\"}",
    );
    assert_eq!(edited.status.code(), Some(0), "{}", stderr(&edited));
    let created = srl(&["create", "vocab/birds", "--dir", d]);
    assert_eq!(stdout(&created), "vocab/birds  vocab\n");
    let added = srl_with_input(
        &["add", "vocab/birds", "--stdin", "--dir", d],
        "{\"Q\": \"鳥\", \"A\": \"bird\"}",
    );
    assert_eq!(added.status.code(), Some(0), "{}", stderr(&added));
    let data = read(&tmp, "vocab.json");
    assert!(
        data.contains("a cat") && data.contains("vocab/birds") && !data.contains("draft"),
        "{data}"
    );
    assert!(srl(&["check", "--dir", d]).status.success());
}

#[test]
fn items_move_between_a_source_program_and_files() {
    let tmp = store_with_program(
        &[("kanji/fish.jsonl", FISH)],
        WORDS,
        "\n[sources.items]\ndriver = \"filesystem\"\n",
    );
    let d = dir(&tmp);
    let moved = srl(&["move", "cat001", "tuna01", "kanji/fish.jsonl", "--dir", d]);
    assert_eq!(moved.status.code(), Some(0), "{}", stderr(&moved));
    // An item already in the collection is left as it is.
    assert_eq!(stdout(&moved), "cat001\n");
    assert_eq!(
        read(&tmp, "kanji/fish.jsonl"),
        format!("{FISH}{{\"id\":\"cat001\",\"Q\":\"猫\",\"A\":\"cat\"}}\n")
    );
    assert!(!read(&tmp, "vocab.json").contains("cat001"));
    calls(&tmp);
    let back = srl(&["move", "cat001", "saba01", "vocab/words", "--dir", d]);
    assert_eq!(back.status.code(), Some(0), "{}", stderr(&back));
    // The program gets the additions first, in one call, verified.
    assert_eq!(
        calls(&tmp),
        ["collections 1", "read 1", "read 1", "write 2", "read 1"]
    );
    assert_eq!(read(&tmp, "kanji/fish.jsonl"), line(FISH, 0));
    let data = read(&tmp, "vocab.json");
    assert!(data.contains("cat001") && data.contains("saba01"), "{data}");
    assert!(srl(&["check", "--dir", d]).status.success());
}

#[test]
fn moving_within_a_source_program_is_one_call() {
    let tmp = store_with_program(
        &[],
        r#"{"collections": {"vocab/words": {"items": [
  {"id": "dog001", "Q": "犬", "A": "dog"}]},
  "vocab/animals": {"items": []}}}"#,
        "",
    );
    let d = dir(&tmp);
    calls(&tmp);
    let moved = srl(&["move", "dog001", "vocab/animals", "--dir", d]);
    assert_eq!(moved.status.code(), Some(0), "{}", stderr(&moved));
    assert_eq!(
        calls(&tmp),
        ["collections 1", "read 1", "read 1", "write 2", "read 1"]
    );
    let found = json_lines(&srl(&["find", "--json", "--dir", d]));
    assert_eq!(found[0]["collection"], "vocab/animals");
}

#[test]
fn a_command_calls_a_source_program_a_fixed_number_of_times() {
    let tmp = store_with_program(&[], WORDS, "");
    let d = dir(&tmp);
    assert!(srl(&["find", "--dir", d]).status.success());
    assert_eq!(calls(&tmp), ["collections 1", "read 1"]);
    // Context is never asked of a source.
    assert!(srl(&["next", "--json", "--dir", d]).status.success());
    assert_eq!(calls(&tmp), ["collections 1", "read 1"]);
    assert!(
        srl(&["show", "cat001", "--json", "--dir", d])
            .status
            .success()
    );
    assert_eq!(calls(&tmp), ["collections 1", "read 1"]);
    assert!(srl(&["sources", "--dir", d]).status.success());
    assert_eq!(calls(&tmp), ["describe 1"]);
    // A new collection is asked of the program once, before it is written,
    // and must be listed after.
    let created = srl(&["create", "fish", "--dir", d]);
    assert!(created.status.success(), "{}", stderr(&created));
    assert_eq!(
        calls(&tmp),
        [
            "collections 1",
            "read 1",
            "accepts 1",
            "read 1",
            "write 1",
            "collections 1",
            "read 1"
        ]
    );
    let dry = srl(&["create", "birds", "--dry-run", "--dir", d]);
    assert!(dry.status.success(), "{}", stderr(&dry));
    assert_eq!(
        calls(&tmp),
        ["collections 1", "read 1", "accepts 1", "write 1"]
    );
    assert!(!read(&tmp, "vocab.json").contains("birds"));
}

#[test]
fn in_matches_a_source_program_s_collection_by_its_name_or_the_names_it_gives() {
    let tmp = store_with_program(&[], WORDS, "");
    let d = dir(&tmp);
    let found = |selector: &str| lines(&srl(&["find", selector, "--dir", d])).len();
    // Without `in`, its name, as written, and nothing else.
    assert_eq!(found("in:vocab/words"), 2);
    assert_eq!(found("in:vocab"), 0);
    assert_eq!(found("in:words"), 0);
    let tmp = store_with_program(
        &[],
        WORDS,
        "raw_call = \"collections\"\nraw_output = '{\"collection\": \"vocab/words\", \"in\": [\"v1.2\", \"Words\"]}'\n",
    );
    let d = dir(&tmp);
    let found = |selector: &str| lines(&srl(&["find", selector, "--dir", d])).len();
    assert_eq!(found("in:v1.2"), 2);
    assert_eq!(found("in:words"), 2);
    assert_eq!(found("in:v1"), 0);
    assert_eq!(found("in:vocab/words"), 0);
    // collection: takes its name whatever names it gives.
    assert_eq!(found("collection:vocab/words"), 2);
    assert_eq!(found("collection:words"), 0);
    assert_eq!(
        json_lines(&srl(&["collections", "--json", "--dir", d])),
        [
            serde_json::json!({"collection": "vocab/words", "source": "vocab", "in": ["v1.2", "Words"]})
        ]
    );
}

#[test]
fn a_source_program_that_fails_or_breaks_the_protocol_stops_commands() {
    for (more, expected) in [
        (
            "fail = \"read\"\n",
            "the source vocab failed: its call `read` failed: broken",
        ),
        (
            "raw_call = \"read\"\nraw_output = \"not json\\n\"\n",
            "its call `read` printed invalid output",
        ),
        (
            "raw_call = \"read\"\nraw_output = '{\"collection\": \"words\", \"item\": {\"Q\": \"q\"}, \"extra\": 1}'\n",
            "the key `extra`",
        ),
        (
            "raw_call = \"read\"\nraw_output = '{\"collection\": \"words\", \"line\": null, \"item\": {\"Q\": \"q\"}}'\n",
            "the key `line`",
        ),
        (
            "raw_call = \"collections\"\nraw_output = '{\"collection\": \"words\", \"file\": null}'\n",
            "the key `file`",
        ),
        (
            "raw_call = \"read\"\nraw_output = '{\"collection\": \"../x\", \"item\": {\"Q\": \"q\"}}'\n",
            "is not a collection's name",
        ),
    ] {
        let tmp = store_with_program(&[], WORDS, more);
        let output = srl(&["find", "--dir", dir(&tmp)]);
        assert_eq!(output.status.code(), Some(2), "{more}");
        assert!(
            stderr(&output).contains(expected),
            "{more}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_change_a_source_program_refuses_or_doesn_t_make_fails_the_command() {
    let tmp = store_with_program(&[], WORDS, "refuse = \"the database is read-only\"\n");
    let d = dir(&tmp);
    let added = srl_with_input(
        &["add", "vocab/words", "--stdin", "--dir", d],
        "{\"Q\": \"q\", \"A\": \"a\"}",
    );
    assert_eq!(added.status.code(), Some(2));
    assert!(
        stderr(&added)
            .contains("line 1 of standard input is not a valid item: the database is read-only"),
        "{}",
        stderr(&added)
    );
    let tmp = store_with_program(&[], WORDS, "lie = true\n");
    let d = dir(&tmp);
    let added = srl_with_input(
        &["add", "vocab/words", "--stdin", "--dir", d],
        "{\"Q\": \"q\", \"A\": \"a\"}",
    );
    assert_eq!(added.status.code(), Some(2));
    assert!(
        stderr(&added).contains("didn't make exactly the changes"),
        "{}",
        stderr(&added)
    );
    // A collection it creates must be listed after.
    let created = srl(&["create", "fish", "--dir", d]);
    assert_eq!(created.status.code(), Some(2));
    assert!(
        stderr(&created).contains("didn't make exactly the changes"),
        "{}",
        stderr(&created)
    );
    // A collection the program doesn't create is refused before it is asked
    // to write.
    let tmp = store_with_program(&[], WORDS, "creates = [\"vocab/words\"]\n");
    let d = dir(&tmp);
    let created = srl(&["create", "vocab/fish", "--dir", d]);
    assert_eq!(created.status.code(), Some(2));
    assert!(
        stderr(&created).contains("no source accepts it (vocab: it matches none of `creates`)"),
        "{}",
        stderr(&created)
    );
    calls(&tmp);
    // A refused creation is the program's reason.
    let tmp = store_with_program(&[], WORDS, "refuse = \"the database is read-only\"\n");
    let created = srl(&["create", "fish", "--dir", dir(&tmp)]);
    assert_eq!(
        stderr(&created),
        "srl: cannot create fish: the database is read-only; nothing was created\n"
    );
}

/// A web service on `127.0.0.1` for the test source's `url`: it keeps a
/// store's items as one resource, `/data`, and gives it with an `ETag`
/// (304 when the `If-None-Match` is current), replaces it on `PUT` (412
/// when the `If-Match` isn't current), and refuses requests without the
/// bearer token `secret` with 401. Each request is logged as its method
/// and the status it got.
struct Service {
    url: String,
    data: std::sync::Arc<std::sync::Mutex<(u64, String)>>,
    requests: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Service {
    #[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
    fn start(data: &str) -> Self {
        use std::io::{BufRead as _, BufReader, Read as _};
        use std::sync::{Arc, Mutex};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new((1_u64, data.to_owned())));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (shared, log) = (Arc::clone(&state), Arc::clone(&requests));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut head = Vec::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    head.push(line.trim_end().to_owned());
                }
                let header = |name: &str| {
                    head.iter()
                        .filter_map(|line| line.split_once(": "))
                        .find(|(key, _)| key.eq_ignore_ascii_case(name))
                        .map(|(_, value)| value.to_owned())
                };
                let length = header("Content-Length").map_or(0, |length| length.parse().unwrap());
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let method = head.first().unwrap().split(' ').next().unwrap().to_owned();
                let mut data = shared.lock().unwrap();
                let etag = format!("\"v{}\"", data.0);
                let (status, answer) =
                    if header("Authorization").as_deref() != Some("Bearer secret") {
                        (401, "a bearer token is needed".to_owned())
                    } else if method == "GET"
                        && header("If-None-Match").as_deref() == Some(etag.as_str())
                    {
                        (304, String::new())
                    } else if method == "GET" {
                        (200, data.1.clone())
                    } else if header("If-Match").as_deref() != Some(etag.as_str()) {
                        (412, "it changed".to_owned())
                    } else {
                        *data = (data.0 + 1, String::from_utf8(body).unwrap());
                        (200, String::new())
                    };
                let etag = format!("\"v{}\"", data.0);
                log.lock().unwrap().push(format!("{method} {status}"));
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nETag: {etag}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                )
                .unwrap();
            }
        });
        Self {
            url,
            data: state,
            requests,
        }
    }

    /// The requests since the last call, as `METHOD STATUS`.
    #[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
    fn requests(&self) -> Vec<String> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }

    /// The items the service keeps.
    #[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
    fn data(&self) -> String {
        self.data.lock().unwrap().1.clone()
    }
}

#[test]
fn a_source_program_of_a_web_service_checks_its_settings_with_it_and_caches_its_answers() {
    let service = Service::start(WORDS);
    let more = format!(
        "url = \"{}\"\ntoken = \"secret\"\ncache = \"service-cache.json\"\n",
        service.url
    );
    let tmp = store_with_program(&[], "", &more);
    let d = dir(&tmp);
    // Two calls, each a request; the second is answered from the cache.
    let found = srl(&["find", "--dir", d]);
    assert_eq!(found.status.code(), Some(0), "{}", stderr(&found));
    assert_eq!(lines(&found).len(), 2);
    assert_eq!(service.requests(), ["GET 200", "GET 304"]);
    assert!(srl(&["find", "--dir", d]).status.success());
    assert_eq!(service.requests(), ["GET 304", "GET 304"]);
    // A change: read, written with the version read, and read again.
    let edited = srl_with_input(
        &["edit", "--stdin", "--dir", d],
        "{\"id\": \"cat001\", \"Q\": \"猫\", \"A\": \"a cat\"}",
    );
    assert_eq!(edited.status.code(), Some(0), "{}", stderr(&edited));
    assert_eq!(
        service.requests(),
        [
            "GET 304", "GET 304", "GET 304", "GET 304", "PUT 200", "GET 200"
        ]
    );
    assert!(service.data().contains("a cat"));
    // The settings are the program's to check, here by the service.
    let more = format!("url = \"{}\"\ntoken = \"wrong\"\n", service.url);
    let tmp = store_with_program(&[], "", &more);
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("the service answered 401: a bearer token is needed"),
        "{}",
        stderr(&output)
    );
}

/// Asserts that `output` is a refusal: status 2, nothing on standard
/// output, and no panic, whatever `what` was.
fn assert_refused(output: &Output, what: &str) {
    assert_eq!(output.status.code(), Some(2), "{what}: {}", stderr(output));
    assert_eq!(output.stdout, b"", "{what}");
    assert!(
        !stderr(output).contains("panicked"),
        "{what}: {}",
        stderr(output)
    );
}

/// A folder holding `secret.md`, which no store may show, and a store in
/// its folder `store`, with `files` written in it: the folder and the
/// store's path.
#[expect(clippy::unwrap_used, reason = "a test helper should fail loudly")]
fn store_beside_a_secret(files: &[(&str, &str)]) -> (TempDir, String) {
    let outer = TempDir::new().unwrap();
    fs::write(outer.path().join("secret.md"), "TOP SECRET\n").unwrap();
    let store = outer.path().join("store");
    let store = store.to_str().unwrap().to_owned();
    assert_eq!(srl(&["init", &store]).status.code(), Some(0));
    for (path, text) in files {
        let file = Path::new(&store).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    (outer, store)
}

/// Every format of the `filesystem` driver, at the top of the store.
const EVERY_FORMAT: &str =
    "[sources.items]\ndriver = \"filesystem\"\ninclude = [\"*.jsonl\", \"*.json\", \"*.xml\"]\n";

#[test]
fn hostile_collection_files_are_errors_in_the_store_not_crashes() {
    let deep =
        |open: &str, close: &str| format!("{}{}", open.repeat(100_000), close.repeat(100_000));
    let laughs = "<!DOCTYPE items [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\"><!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\">]>\n<items><item id=\"aaa1\"><Q>&c;</Q><A>a</A></item></items>\n";
    let external = "<!DOCTYPE items [<!ENTITY x SYSTEM \"secret.txt\">]>\n<items><item id=\"aaa1\"><Q>&x;</Q><A>a</A></item></items>\n";
    let doctype = "a.xml: line 1: a file holds one `<items>` element";
    for (path, text, expected) in [
        ("a.json", deep("[", "]"), "a.json: "),
        (
            "a.jsonl",
            format!("{{\"Q\": {}}}\n", deep("[", "]")),
            "a.jsonl: line 1: ",
        ),
        (
            "a.xml",
            format!(
                "<items><item id=\"aaa1\"><Q>{}</Q><A>a</A></item></items>\n",
                deep("<b>", "</b>")
            ),
            "the field `<Q>` holds an element",
        ),
        // No entity is ever expanded, nor a file outside the collection read.
        ("a.xml", laughs.to_owned(), doctype),
        ("a.xml", external.to_owned(), doctype),
        (
            "a.xml",
            "<items><item id=\"aaa1\"><Q>&nope;</Q><A>a</A></item></items>\n".to_owned(),
            "unrecognized entity `nope`",
        ),
        (
            "a.jsonl",
            "{\"id\": \"aaa1\", \"id\": \"bbb1\", \"Q\": \"q\", \"A\": \"a\"}\n".to_owned(),
            "the key `id` appears twice",
        ),
        (
            "a.json",
            "{\"id\": \"aaa1\", \"Q\": \"q\", \"A\": \"a\"}".to_owned(),
            "is not a JSON array",
        ),
    ] {
        let tmp = store(&[
            (".srl/config.toml", EVERY_FORMAT),
            ("secret.txt", "TOP SECRET\n"),
            (path, text.as_str()),
        ]);
        for command in ["find", "check"] {
            let output = srl(&[command, "--dir", dir(&tmp)]);
            let what = format!("{command} {expected}");
            assert_refused(&output, &what);
            assert!(
                stderr(&output).contains(expected),
                "{what}: {}",
                stderr(&output)
            );
            assert!(!stderr(&output).contains("TOP SECRET"), "{what}");
        }
    }
    // A collection that isn't UTF-8 is refused too, naming it.
    let tmp = store(&[]);
    write_bytes(
        &tmp,
        "a.jsonl",
        b"{\"id\": \"aaa1\", \"Q\": \"\xff\", \"A\": \"a\"}\n",
    );
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_refused(&output, "not UTF-8");
    assert!(
        stderr(&output).contains("srl: a.jsonl: it is not UTF-8, as every collection must be\n"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn see_never_names_a_file_outside_the_notes_whatever_its_source() {
    for see in [
        "../secret.md".to_owned(),
        "sub/../../secret.md".to_owned(),
        // The secret's own absolute path, with the platform's separators.
        String::new(),
        "./sub/n.md".to_owned(),
        "sub//n.md".to_owned(),
        "sub/n.md/".to_owned(),
        "sub\\n.md".to_owned(),
        "dir.md".to_owned(),
        ".srl/config.toml".to_owned(),
        "a.jsonl".to_owned(),
    ] {
        let (outer, d) = store_beside_a_secret(&[
            ("sub/n.md", "# n\n"),
            ("dir.md/inside.md", "# inside\n"),
            (
                "a.jsonl",
                "{\"id\": \"aaa1\", \"Q\": \"q\", \"A\": \"a\"}\n",
            ),
        ]);
        let see = if see.is_empty() {
            outer.path().join("secret.md").to_str().unwrap().to_owned()
        } else {
            see
        };
        let item = serde_json::json!({"id": "bbb1", "see": see, "Q": "q", "A": "a"});
        fs::write(Path::new(&d).join("b.jsonl"), format!("{item}\n")).unwrap();
        for args in [&["show", "bbb1"][..], &["next", "--json"], &["find"]] {
            let output = srl(&[args, &["--dir", d.as_str()]].concat());
            assert_refused(&output, &format!("{args:?} with see {see}"));
            assert!(
                stderr(&output).contains("b.jsonl: item bbb1: `see`"),
                "{see}: {}",
                stderr(&output)
            );
            assert!(!stderr(&output).contains("TOP SECRET"), "{see}");
        }
    }
}

#[test]
fn add_refuses_collection_names_that_leave_the_store_or_hide_in_it() {
    let (outer, d) = store_beside_a_secret(&[("sub/n.md", "# n\n")]);
    let item = "{\"Q\": \"q\", \"A\": \"a\"}\n";
    for name in [
        "../escape.jsonl",
        "../../escape.jsonl",
        "/escape.jsonl",
        "sub/../../escape.jsonl",
        "./escape.jsonl",
        ".hidden/escape.jsonl",
        ".srl/escape.jsonl",
        "sub//escape.jsonl",
        "sub/",
        "",
        "sub\\escape.jsonl",
        "c:/escape.jsonl",
    ] {
        let added = srl_with_input(&["add", name, "--stdin", "--dir", &d], item);
        assert_refused(&added, name);
        assert!(
            stderr(&added).contains("nothing was added"),
            "{name}: {}",
            stderr(&added)
        );
    }
    // Nothing was written, inside the store or beside it.
    let mut beside = fs::read_dir(outer.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    beside.sort();
    assert_eq!(beside, ["secret.md", "store"]);
    assert_eq!(srl(&["collections", "--dir", &d]).status.code(), Some(1));
}

#[test]
fn an_id_in_two_sources_or_a_collection_a_program_takes_from_a_file_is_an_error() {
    let (dog, other) = (
        "{\"id\": \"dog001\", \"Q\": \"q\", \"A\": \"a\"}\n",
        "{\"id\": \"zzz001\", \"Q\": \"q\", \"A\": \"a\"}\n",
    );
    let items = "\n[sources.items]\ndriver = \"filesystem\"\n";
    let tmp = store_with_program(&[("words.jsonl", dog)], WORDS, items);
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_refused(&output, "the same ID in two sources");
    assert!(
        stderr(&output)
            .contains("words.jsonl: item 1: the ID dog001 is also used by an item of vocab/words"),
        "{}",
        stderr(&output)
    );
    // The program lists a collection whose name is a file's of `items`.
    let more = format!(
        "raw_call = \"collections\"\nraw_output = \"{{\\\"collection\\\": \\\"words.jsonl\\\"}}\\n{{\\\"collection\\\": \\\"vocab/words\\\"}}\\n\"\n{items}"
    );
    let tmp = store_with_program(&[("words.jsonl", other)], WORDS, &more);
    let output = srl(&["find", "--dir", dir(&tmp)]);
    assert_refused(&output, "a collection two sources give");
    assert!(
        stderr(&output).contains("words.jsonl: the sources items and vocab both give it"),
        "{}",
        stderr(&output)
    );
    // Commands that read no item stop on it too, if they list collections.
    let output = srl(&["collections", "--dir", dir(&tmp)]);
    assert_refused(
        &output,
        "srl collections with a collection two sources give",
    );
    assert!(
        stderr(&output).contains("words.jsonl: the sources items and vocab both give it"),
        "{}",
        stderr(&output)
    );
    assert_eq!(srl(&["sources", "--dir", dir(&tmp)]).status.code(), Some(0));
}

#[test]
fn a_source_program_that_lies_about_its_items_stops_commands() {
    let item = |collection: &str, id: &str| {
        format!(
            "{{\\\"collection\\\": \\\"{collection}\\\", \\\"item\\\": {{\\\"id\\\": \\\"{id}\\\", \\\"Q\\\": \\\"q\\\", \\\"A\\\": \\\"a\\\"}}}}"
        )
    };
    let answer = |output: String| format!("raw_call = \"read\"\nraw_output = \"{output}\\n\"\n");
    let mut cases = vec![
        (
            answer(format!(
                "{}\\n{}",
                item("vocab/words", "aaa001"),
                item("vocab/words", "aaa001")
            )),
            "vocab/words: item 2: the ID aaa001 is also used by an item of vocab/words".to_owned(),
        ),
        (
            answer(item("elsewhere", "aaa001")),
            "elsewhere: the source vocab gives an item in it, but doesn't list it".to_owned(),
        ),
        (
            answer(item("vocab/words", "AAA001")),
            "`AAA001` is not an item ID".to_owned(),
        ),
    ];
    for name in ["/abs", "a//b", "a/./b", "a\\\\\\\\b"] {
        cases.push((
            format!("raw_call = \"collections\"\nraw_output = \"{{\\\"collection\\\": \\\"{name}\\\"}}\\n\"\n"),
            "is not a collection's name".to_owned(),
        ));
    }
    cases.push((
        "raw_call = \"collections\"\nraw_output = \"{\\\"collection\\\": \\\"vocab/words\\\"}\\n{\\\"collection\\\": \\\"vocab/words\\\"}\\n\"\n".to_owned(),
        "its call `collections` printed invalid output: the collection `vocab/words` is listed twice".to_owned(),
    ));
    // Text the protocol asks for is never blank.
    cases.push((
        answer("{\\\"collection\\\": \\\"vocab/words\\\", \\\"error\\\": \\\" \\\"}".to_owned()),
        "its call `read` printed invalid output: `error` is blank".to_owned(),
    ));
    cases.push((
        "raw_call = \"collections\"\nraw_output = \"{\\\"collection\\\": \\\"\\\"}\\n\"\n"
            .to_owned(),
        "its call `collections` printed invalid output: `collection` is blank".to_owned(),
    ));
    // `in` lists values `in:` can take.
    for (names, expected) in [
        ("\"words\"", "`in` must be a list of texts"),
        ("[1]", "`in` must be a list of texts"),
        ("[]", "`in` is an empty list"),
        ("[\"\"]", "`` in `in` is not a value `in:` can take"),
        (
            "[\"two words\"]",
            "`two words` in `in` is not a value `in:` can take",
        ),
        ("[\"a,b\"]", "`a,b` in `in` is not a value `in:` can take"),
        ("[\"w\", \"w\"]", "`w` is given twice in `in`"),
    ] {
        cases.push((
            format!(
                "raw_call = \"collections\"\nraw_output = '{{\"collection\": \"vocab/words\", \"in\": {names}}}'\n"
            ),
            format!("its call `collections` printed invalid output: {expected}"),
        ));
    }
    for (more, expected) in cases {
        let tmp = store_with_program(&[], WORDS, &more);
        let output = srl(&["find", "--dir", dir(&tmp)]);
        assert_refused(&output, &more);
        assert!(
            stderr(&output).contains(&expected),
            "{more}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_source_program_s_answers_to_changes_are_checked_before_anything_counts() {
    // A write answered with too few lines changes nothing that srl reports
    // as done.
    let tmp = store_with_program(&[], WORDS, "raw_call = \"write\"\nraw_output = \"\"\n");
    let added = srl_with_input(
        &["add", "vocab/words", "--stdin", "--dir", dir(&tmp)],
        "{\"Q\": \"q\", \"A\": \"a\"}",
    );
    assert_refused(&added, "a write without answers");
    assert!(
        stderr(&added).contains("it printed 0 lines for 1 input lines"),
        "{}",
        stderr(&added)
    );
    assert_eq!(read(&tmp, "vocab.json"), WORDS);
    for (answer, dry_run) in [
        ("{\\\"error\\\": \\\"\\\"}", false),
        ("{\\\"preview\\\": \\\"\\\"}", true),
    ] {
        let more = format!("raw_call = \"write\"\nraw_output = \"{answer}\\n\"\n");
        let tmp = store_with_program(&[], WORDS, &more);
        let mut args = vec!["add", "vocab/words", "--stdin", "--dir", dir(&tmp)];
        if dry_run {
            args.push("--dry-run");
        }
        let added = srl_with_input(&args, "{\"Q\": \"q\", \"A\": \"a\"}");
        assert_refused(&added, answer);
        assert!(
            stderr(&added).contains("its call `write` printed invalid output: `"),
            "{answer}: {}",
            stderr(&added)
        );
        assert!(
            stderr(&added).contains("` is blank"),
            "{answer}: {}",
            stderr(&added)
        );
        assert_eq!(read(&tmp, "vocab.json"), WORDS);
    }
    // A program that can't say whether it creates a collection fails `srl
    // create` as itself, not as a source that refuses the name.
    for (answer, expected) in [
        ("{\\\"error\\\": \\\" \\\"}", "`error` is blank"),
        ("{\\\"ok\\\": false}", "a line is neither `ok` nor `error`"),
        ("{\\\"ok\\\": true, \\\"why\\\": 1}", "the key `why`"),
    ] {
        let tmp = store_with_program(
            &[],
            WORDS,
            &format!("raw_call = \"accepts\"\nraw_output = \"{answer}\\n\"\n"),
        );
        let added = srl(&["create", "vocab/fish", "--dir", dir(&tmp)]);
        assert_refused(&added, "an accepts that fails");
        assert!(
            stderr(&added).starts_with(
                "srl: the source vocab failed: its call `accepts` printed invalid output: "
            ) && stderr(&added).contains(expected),
            "{answer}: {}",
            stderr(&added)
        );
        assert_eq!(read(&tmp, "vocab.json"), WORDS);
    }
    // So does one whose `describe` has no settings, for `srl sources`.
    let tmp = store_with_program(
        &[],
        WORDS,
        "raw_call = \"describe\"\nraw_output = \"{\\\"description\\\": \\\"d\\\", \\\"settings\\\": []}\\n\"\n",
    );
    let sources = srl(&["sources", "--dir", dir(&tmp)]);
    assert_eq!(sources.status.code(), Some(2));
    assert!(
        stderr(&sources)
            .contains("its call `describe` printed invalid output: `settings` must be an object"),
        "{}",
        stderr(&sources)
    );
}

#[test]
fn a_bad_configuration_refuses_every_command_and_writes_nothing() {
    for (config, expected) in [
        ("new_per_day = \n", "is not a valid configuration"),
        (
            "[sources.Items]\ndriver = \"filesystem\"\n",
            "sources.Items",
        ),
        (
            "[sources.items]\ndriver = \"filesystem\"\nprogram = [\"x\"]\n",
            "not both",
        ),
        (
            "[sources.items]\nprogram = []\n",
            "`sources.items.program` is empty",
        ),
        (
            "[sources.items]\nprogram = [\"no-such-program-for-srl-tests\"]\n",
            "cannot find its program `no-such-program-for-srl-tests`",
        ),
        (
            "[sources.items]\ndriver = \"filesystem\"\ninclude = \"**/*.jsonl\"\n",
            "expected a sequence in `include`; fix it",
        ),
        (
            "[sources.items]\ninclude = [\"**/*.jsonl\"]\n",
            "a source has a `driver` or a `program`:",
        ),
        ("[context]\nbogus = 1\n", "unknown field `bogus`"),
        ("[schedule]\ndesired_retention = 1.0\n", "desired_retention"),
    ] {
        let tmp = japanese();
        let d = dir(&tmp);
        write(&tmp, ".srl/config.toml", config);
        let found = srl(&["find", "--dir", d]);
        assert_refused(&found, config);
        assert!(
            stderr(&found).contains(expected),
            "{config}: {}",
            stderr(&found)
        );
        // One plain message, on one line.
        assert_eq!(
            stderr(&found).lines().count(),
            1,
            "{config}: {}",
            stderr(&found)
        );
        let added = srl_with_input(
            &["add", "new.jsonl", "--stdin", "--dir", d],
            "{\"Q\": \"q\", \"A\": \"a\"}\n",
        );
        assert_refused(&added, config);
        assert!(!tmp.path().join("new.jsonl").exists(), "{config}");
        let reviewed = srl(&["review", "tuna01", "--rating", "3", "--dir", d]);
        assert_refused(&reviewed, config);
        assert_eq!(
            fs::read_dir(tmp.path().join(".srl/log")).unwrap().count(),
            0,
            "{config}"
        );
    }
}

#[test]
fn a_reader_that_stops_reading_ends_srl_quietly_without_a_panic() {
    use std::io::{BufRead as _, BufReader};
    let items = (0..20_000)
        .map(|n| format!("{{\"id\": \"i{n}\", \"Q\": \"q\", \"A\": \"a\"}}\n"))
        .collect::<Vec<_>>()
        .concat();
    let tmp = store(&[("a.jsonl", &items)]);
    let mut child = srl_command()
        .args(["find", "--dir", dir(&tmp)])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Like `srl find | head -1`: one line read, then the pipe is closed.
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert_eq!(first, "i0  a.jsonl  q\n");
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stderr(&output), "");
}
