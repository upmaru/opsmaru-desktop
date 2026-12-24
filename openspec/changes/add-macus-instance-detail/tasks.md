# Tasks

Implementation starts after the owner approves this plan. Section 1 is one pull request, sections 2 and 3 another.

## 1. Live reading

- [x] 1.1 Add the `instance` topic for one project and name to the channel machine, with fixtures written from the server source at a pinned Macus revision. Test each join reply, `snapshot`, every reason in the design, an unknown reason, `watch_limit`, `invalid_topic`, a server without the topic, wrong versions, missing fields, names the server refuses, a project name containing `:`, and late replies after leaving or opening another instance.
- [x] 1.2 Add the product-neutral reading, process tree and states to `crates/observation`. Test missing parents, a parent loop, a repeated PID, a PID reused with another start time, deep nesting, missing figures, more than 4,096 processes, a command line at 4 KiB and unsafe characters. Test every state, including that only a new snapshot makes a reading current and that time alone never makes it old.
- [x] 1.3 Join and leave as in decision 2. Test going back, page changes, a hidden window, the menu alone, a stopped instance that starts, deletion, losing only this topic, losing the connection and removed access. Test that a new instance with the same name is not joined after a reported removal, including after a reconnect and a hidden window. Test a replacement made while the connection is down, one made while the window is hidden and one the server never reports. In each, verify that the app follows the name and that the new snapshot replaces the whole reading. In the first two, verify that no reading from before the gap is shown as current. Verify that at most one `instance` topic is joined, that nothing is requested on a timer, and that the list and Overview stay current.
- [x] 1.4 Keep arguments and working directories in a type with no readable debug output. Run every message and failure of 1.1 to 1.3 with marker values and verify that no error, detail text, debug output, standard output or file contains them. Verify that production installs no logger, and that leaving, hiding, stopping and losing access drop the reading.
- [x] 1.5 Add the redaction in decision 6 to `crates/observation`. Test every row of [the cases](#redaction-cases), every listed name, prefix and program, invisible characters and line breaks inside a name, and the same rules on a working directory. Verify that a mask never varies with the value, that no hidden value is in the masked text, accessible text or debug output, and that random input neither panics nor takes more than linear time. Verify that no dependency was added.

## 2. Instance view

- [x] 2.1 Open and close the view from the list. Test **Open**, Enter, double-click, **Back to Instances**, Escape, Command-[ and the sidebar. Test the focus, accessible names and single announcement in decision 1, the return to the same row, and the return when that instance is gone. Verify that Omacus is unchanged.
- [x] 2.2 Build the summary and process tree. Test at 960 × 640 and 800 × 540 in both themes. Test that selection, focus and scroll position hold while processes start, exit and reorder, and that row labels give the level and parent.
- [x] 2.3 Show the selected process's details. Test a long command line, quoted arguments, no arguments and no working directory. Verify with marker values that arguments and directories appear for that process only, and in no other text or accessible label.
- [x] 2.4 Hide recognized values by default and add **Show hidden values**. Test it by pointer, Enter, Space and accessible press, its label, focus and announcements, and that it is absent when nothing is hidden. Verify that values are hidden again after each event in decision 6, including a process that changes its command line while keeping its PID and start time. Verify that the accessible text equals the visible text with "hidden value" for each mask, that no announcement contains a value, and that the note about other secrets shows with and without a mask and says that hidden values are showing exactly while they are.
- [x] 2.5 Build every state in decision 4. Test text, icon, accessible name and announcement, that old readings are marked or cleared as listed, and that no control changes an instance or process.
- [x] 2.6 Add review scenarios with invented processes for a live container, a live VM, 4,096 processes, a process with hidden values and each other state. Update the README, workspace guide, `docs/macus.md`, icon record and candidate inventory. Say in the guide that an instance is identified by project and name, so a replacement can go unnoticed.

## 3. Boundaries

- [x] 3.1 Extend the isolation check so that Linux and design review contain no instance subscription and production contains no invented processes. Verify that no dependency or permission was added.
- [x] 3.2 Review every committed fixture, screenshot and record for real process data before opening each pull request. Record how each fixture was written.

## 4. Client checks, fixtures only

- [x] 4.1 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Record revisions and results in `docs/macus.md` as fixture evidence.
- [x] 4.2 In a release build, apply a changed snapshot of 4,096 processes with the largest accepted message every 2 seconds for 10 minutes. Verify that reading and building stay off the UI thread and take under 500 ms, that the UI update takes under 16 ms, and that memory stops growing. Record the machine and the measurements.

## 5. Packaged app and native window, without a real Macus

- [ ] 5.1 Assemble the packaged app from a verified candidate. Start it with a temporary home and an empty state directory. Verify that it opens, offers no instance to open, leaves the state directory as it was and contains no sample data.
- [ ] 5.2 In the native design review on macOS, open an instance, read the tree and one process, show and hide its hidden values, and go back with VoiceOver and with the keyboard alone. Verify that live readings do not interrupt VoiceOver and that it never reads a hidden value. Record the OS and revision.

## 6. Isolated Macus, only with the owner's explicit OK

Use a temporary home, an isolated state directory and test instances whose processes the test starts. Never use the owner's installation. Do section 5 of `add-macus-instances` first, because it connects the app. Record counts, states and timings, never a process list from another instance.

- [ ] 6.1 Open a container with BusyBox, a container with systemd and a VM. Compare processes, start time, CPU, memory and addresses with `ps` and `incus info`. Start and end a process and check that the tree follows.
- [ ] 6.2 Go back, change page, hide the window and quit. After each, check that the script inside the instance ends within 10 seconds.
- [ ] 6.3 Stop, start, freeze, rename and delete the open instance. Replace it with one of the same name while the window is visible, while it is hidden and while the server is stopped, and record what the view shows. Open one without a shell and a VM without the agent. Repeat across a server restart and an upgrade. Check each state against decision 4.
- [ ] 6.4 Measure the script's CPU use in an idle instance and in one with 1,000 processes. Search the app's output, the server log and the state directory for a marker argument, and report any match in Macus as a separate issue.
- [ ] 6.5 Repeat 5.2 in the packaged app with a live instance. Record the hardware, OS, both revisions and redacted results apart from sections 4 and 5.

## Redaction cases

Tasks 1.5 and 2.4 use these cases. They define the rules in decision 6 where words leave doubt. All values are invented and none has the form of a real credential. The command line is written as in a shell, and `✂` marks one cut at 4 KiB. The full tests add every name, prefix and program in decision 6.

Hidden:

| Command line | Shown | Tests |
| --- | --- | --- |
| `server --password example-one --port 80` | `server --password •••••• --port 80` | Value after an option |
| `server --password=` | `server --password=••••••` | An empty value looks the same |
| `server --db-password "two words" -v` | `server --db-password •••••• -v` | A value with a space, whose quotes would give it away |
| `server --apiKey a1 -DdbPassword=b2 --clientsecret=c3` | `server --apiKey •••••• -DdbPassword=•••••• --clientsecret=••••••` | Spellings of a name |
| `env PGPASSWORD=example-one API_TOKEN_2=example-two psql` | `env PGPASSWORD=•••••• API_TOKEN_2=•••••• psql` | Assignments |
| `kubectl create secret generic app --from-literal=password=a,b` | `kubectl create secret generic app --from-literal=password=••••••` | An assignment inside an option |
| `sh -c "./run --token example-one --port 80"` | `sh -c "./run --token •••••• --port 80"` | A command inside one argument |
| `psql "host=db password=example-one user=app"` | `psql "host=db password=•••••• user=app"` | An assignment among others |
| `app '{"password":"example one","port":80}'` | `app {"password":"••••••","port":80}` | JSON |
| `app '{"password":"one\"two"}'` | `app {"password":"••••••"}` | An escaped quote inside a value |
| `isql "Server=db;UID=app;PWD=example-one;Port=80"` | `isql Server=db;UID=app;PWD=••••••;Port=80` | A connection string, where `PWD` is a password |
| `app postgres://app:example-one@db/main` | `app postgres://app:••••••@db/main` | Password in a URL |
| `git clone https://example-one@host.example/repo` | `git clone https://••••••@host.example/repo` | Token as a web address user |
| `pip install git+https://example-one@host.example/repo` | `pip install git+https://••••••@host.example/repo` | The same behind another scheme |
| `curl "https://host.example/?page=2&access_token=example-one&size=5"` | `curl https://host.example/?page=2&access_token=••••••&size=5` | URL query |
| `curl -H "Authorization: Bearer example-one" https://host.example` | `curl -H "Authorization: ••••••" https://host.example` | Header |
| `curl -H Authorization: Bearer example-one https://host.example` | `curl -H Authorization: •••••• •••••• https://host.example` | Header split across arguments |
| `curl -H Authorization:Basic example-one https://host.example` | `curl -H Authorization:•••••• •••••• https://host.example` | Only the scheme joined to the header |
| `sh -c "curl -H 'Authorization: Basic example-one' https://host.example"` | `sh -c "curl -H 'Authorization: ••••••' https://host.example"` | Header quoted inside one argument |
| `app "-----BEGIN PRIVATE KEY----- example-one -----END PRIVATE KEY-----" --port 80` | `app •••••• --port 80` | Key block |
| `app eyJleGFtcGxl.ZXhhbXBsZQ.c2ln` | `app ••••••` | JWT |
| `app ghp_example0example0example0` | `app ••••••` | Known prefix |
| `sshpass -p example-one ssh host.example -p 22` | `sshpass -p •••••• ssh host.example -p 22` | `-p` of a known program, once |
| `mysql -uapp -pexample-one -P 3306` | `mysql -uapp -p•••••• -P 3306` | Joined short option |
| `curl -u app:example-one https://host.example` | `curl -u app:•••••• https://host.example` | User and password |
| `app --token example-o ✂` | `app --token ••••••` | Value cut |
| `app postgres://app:example-o ✂` | `app postgres://••••••` | URL cut before its host |
| `app eyJleGFt ✂` | `app ••••••` | JWT cut |
| `app ghp_exam ✂` | `app ••••••` | Known prefix cut |
| `app "-----BEGIN PRIVATE KEY----- example-o" ✂` | `app ••••••` | Key block cut |

Shown, because hiding it would be a mistake:

| Command line | Shown | Tests |
| --- | --- | --- |
| `server --port 80 -p 80` | `server --port 80 -p 80` | `-p` as a port |
| `server --key /etc/tls/app.pem --sort-key name` | `server --key /etc/tls/app.pem --sort-key name` | A bare `key` and a sort key |
| `server --password-file /run/app/password --password-stdin` | `server --password-file /run/app/password --password-stdin` | Names that describe a file or an input |
| `llm --max-tokens 4096 --tokenizer bert` | `llm --max-tokens 4096 --tokenizer bert` | A count, and a word that only contains `token` |
| `server --auth-mode none --no-auth 80` | `server --auth-mode none --no-auth 80` | A mode, and an option without a value |
| `server --password --verbose` | `server --password --verbose` | An option in place of the value |
| `env PWD=/srv/app npm_config_cache_directory=/srv/cache run` | `env PWD=/srv/app npm_config_cache_directory=/srv/cache run` | The working directory, and a prefix without a token |
| `curl http://host.example:8080/a@b` | `curl http://host.example:8080/a@b` | A port and an `@` in the path |
| `ssh ssh://git@host.example` | `ssh ssh://git@host.example` | A user without a password |

Hidden although harmless. Accepted, because hiding too much is the safer mistake:

| Command line | Shown | Tests |
| --- | --- | --- |
| `app --credentials /etc/app.json --auth none` | `app --credentials •••••• --auth ••••••` | A file and a mode, hidden although harmless |
| `docker run example/token:1.2` | `docker run example/token:••••••` | An image tag, hidden although harmless |

Missed. Tested so that the limits stay known, and the reason the page never calls the rest safe:

| Command line | Shown | Tests |
| --- | --- | --- |
| `app example-one` | `app example-one` | No name |
| `server -p example-one` | `server -p example-one` | A short option of an unknown program |
| `sudo sshpass -p example-one ssh host.example` | `sudo sshpass -p example-one ssh host.example` | A known program started by another |
| `server --password --example-one` | `server --password --example-one` | A value that looks like an option |
| `server --password my example phrase` | `server --password •••••• example phrase` | A value with spaces that was not quoted |
| `app postgres://app:exam/ple-one@db/main` | `app postgres://app:exam/ple-one@db/main` | A URL whose password has a raw `/`, `?` or `#`. In a valid URL these end the host, as in `http://host.example:8080/a@b` |
