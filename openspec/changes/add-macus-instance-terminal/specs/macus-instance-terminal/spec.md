# Spec Delta

## Purpose

Let the owner work in a shell inside one instance, know whether it is open or has ended, and keep what happens in it between the owner and the instance.

## ADDED Requirements

### Requirement: Open a shell only on request

The app SHALL open a shell only when the owner chooses **Open shell** on the page of an instance that a current list shows as running. One choice SHALL send at most one request to start a shell. The app MUST NOT open a shell again, or send input again, by itself. At most one shell SHALL be open.

#### Scenario: Open in a running instance

- **WHEN** the owner opens the Terminal tab of a running instance and chooses **Open shell**
- **THEN** one shell opens in that instance and the terminal takes focus
- **AND** nothing was sent to the instance before that choice

#### Scenario: Answer lost

- **WHEN** the connection fails after the request was sent and before its answer arrives
- **THEN** the app says that the shell could not be opened and does not send the request again

#### Scenario: Shell ended

- **WHEN** a shell has ended and the instance or the connection becomes available again
- **THEN** no shell opens until the owner chooses **Open shell**

### Requirement: Login shell of a chosen user

The shell SHALL be the login shell of the user the owner typed, starting with root. The name SHALL be checked before it is sent, passed as a separate argument and not saved. If the instance cannot switch users, the app SHALL open a plain shell only for root and otherwise explain that only root is possible.

#### Scenario: Another user

- **WHEN** the owner types a user that exists in the instance and opens a shell
- **THEN** the shell runs as that user with that user's login shell

#### Scenario: Image without su

- **WHEN** the image has `sh` but no `su`
- **THEN** a shell opens for root, and for any other user the app says that only root can open one

#### Scenario: Unsafe name

- **WHEN** the owner types a name that contains a space or starts with `-`
- **THEN** the app says that the name is not valid and sends nothing

### Requirement: Usable terminal

The terminal SHALL show colors, the cursor, programs that use the whole screen, wide characters and scrollback. It SHALL tell the instance its size in columns and rows, and again whenever that changes. Output faster than the app can draw SHALL slow the program down and MUST NOT be dropped, use memory without limit or block the rest of the app.

#### Scenario: Resize

- **WHEN** the owner resizes the window while a shell is open
- **THEN** the program in the shell receives the new number of columns and rows

#### Scenario: A lot of output

- **WHEN** a program prints without pause
- **THEN** the window stays responsive, memory stays limited and Control-C reaches the program

#### Scenario: Reading earlier output

- **WHEN** the owner has scrolled up and new output arrives
- **THEN** the lines on screen stay where they are

### Requirement: Say why a shell is unavailable

When no shell can be opened, the Terminal tab SHALL say why. It SHALL distinguish an instance that is not running, is paused or no longer exists, a list that is not current, an image without a shell, a virtual machine whose agent does not answer and a Macus that is busy. Color alone MUST NOT carry a state.

#### Scenario: Stopped instance

- **WHEN** the instance is stopped
- **THEN** **Open shell** is disabled and the tab says that the instance is not running

#### Scenario: Image without a shell

- **WHEN** the owner opens a shell in an instance whose image has no `sh`
- **THEN** the tab says so and does not suggest that the instance has failed

#### Scenario: Virtual machine without an agent

- **WHEN** the owner opens a shell in a virtual machine whose Incus agent does not answer
- **THEN** the tab says that the machine may still be starting or has no agent

#### Scenario: Paused while open

- **WHEN** the instance is paused while a shell is open
- **THEN** the tab says so, and keys typed meanwhile are not sent then or later

### Requirement: Honest end of a shell

When a shell ends, the app SHALL say so, give the reason as far as it is known and keep the last output readable but marked as ended. It MUST NOT present an ended shell as open, or say that the instance stopped unless a current list confirms it. A lost connection SHALL be described as one, together with what probably happened to the programs in it.

#### Scenario: Normal end

- **WHEN** the owner types `exit`
- **THEN** all output up to the end is shown, the shell is marked as ended and **Open shell** is offered

#### Scenario: Instance stopped

- **WHEN** a shell ends and a current list reports the instance as stopped
- **THEN** the shell is marked as ended because the instance stopped, and none is opened when it starts again

#### Scenario: Status like that of a stop

- **WHEN** the owner types `exit 129` and the list still reports the instance as running
- **THEN** the app shows the exit status and does not say that the instance stopped

#### Scenario: Quick restart

- **WHEN** the instance restarts so quickly that the list never reports it as stopped
- **THEN** the shell is marked as ended with its status or a lost connection, and none is opened after the restart

#### Scenario: Time limit

- **WHEN** Macus closes the shell's connection because of its time limit
- **THEN** the app says that Macus reached a time limit

#### Scenario: Server restarted

- **WHEN** the Macus server restarts while a shell is open
- **THEN** the shell is marked as ended by a lost connection, its last output stays readable, and no input is sent later

#### Scenario: Replaced instance

- **WHEN** the instance is deleted and another gets the same name while a shell is open
- **THEN** the shell ends and is never connected to the new instance

### Requirement: A shell ends with its page

A shell SHALL end when the owner leaves the instance, selects another installation, quits the app or loses access to workloads. Changing between the tabs of the page or hiding the window MUST NOT end it. While the window is hidden, the menu SHALL say that a shell is open. If the owner has typed or pasted into an open shell, the app SHALL ask before an action of theirs inside the app ends it, and keeping the shell SHALL be the default.

#### Scenario: Leave after typing

- **WHEN** the owner has typed into an open shell and goes back to the list
- **THEN** the app asks, and the shell and the page stay unless the owner chooses **End shell**

#### Scenario: Leave an unused shell

- **WHEN** the owner opened a shell, typed nothing and opens another page
- **THEN** the shell ends without a question

#### Scenario: Window hidden

- **WHEN** the owner closes the window while Macus stays in the menu bar and a program runs in the shell
- **THEN** the program continues, the menu says that a shell is open, and the shell is there when the window is shown again

#### Scenario: Access removed

- **WHEN** the owner removes the app's certificate while a shell is open
- **THEN** the shell ends within 5 seconds, its text is dropped and the Instances page explains that access was removed

### Requirement: Untrusted output

The app SHALL treat all output of a shell as untrusted. Output MUST NOT read or change the clipboard, open or offer a link, change the window title, show a notification or put text that a program chose into the shell's input. An answer to a program's question SHALL have a fixed form in which only the cursor's position, the size, and the number and state of a mode vary. Only control sequences on a fixed list SHALL have an effect or get an answer, and a new version of the terminal engine MUST NOT extend that list by itself. The lines and the memory of the scrollback, characters in a cell and the length of a control sequence SHALL be limited.

#### Scenario: Clipboard sequence

- **WHEN** a program prints a sequence that sets or asks for the clipboard
- **THEN** the clipboard is unchanged and nothing from it is sent

#### Scenario: Link and title sequences

- **WHEN** a program prints a link whose text differs from its address, and a new title
- **THEN** only the text is shown, it cannot be clicked, and the window title is unchanged

#### Scenario: Question to the terminal

- **WHEN** a program changes colors and the title, then asks for the colors, the title and a mode
- **THEN** the shell receives the theme's colors and the number and state of that mode, and nothing for the title

#### Scenario: Question that is not on the list

- **WHEN** a program asks for something that the terminal engine could answer but the list does not name, such as the engine's version
- **THEN** nothing is sent to the shell

#### Scenario: Harmful file

- **WHEN** the owner prints random bytes or endless unfinished sequences and combining characters
- **THEN** the app neither fails nor uses memory without limit

### Requirement: Safe paste

Paste SHALL remove control characters other than tabs and line breaks. If the text has a line break and the program does not take pasted text as one block, the app SHALL show the number of lines and the first of them and ask before sending. A paste above the size limit SHALL be refused as a whole.

#### Scenario: Several lines

- **WHEN** the owner pastes three lines into a program that does not take pasted text as one block
- **THEN** nothing is sent until the owner confirms

#### Scenario: Hidden end of a paste

- **WHEN** the pasted text contains the sequence that ends a bracketed paste
- **THEN** the sequence is removed and all of the text arrives as one paste

### Requirement: Private terminal content

What is typed, pasted or shown SHALL be kept in memory only, and dropped when the page closes, access ends or a new shell opens. It MUST NOT appear in logs, errors, diagnostic output, announcements, other parts of the app or any file the app writes. The same applies to the secrets that open the connections. Fixtures, review data and recorded evidence MUST NOT contain content from a real instance, except from one a test created.

#### Scenario: Failure while open

- **WHEN** a connection fails or an answer is malformed while marked text is being typed and shown
- **THEN** no error, diagnostic output or file contains the marked text, a secret or a part of the answer

#### Scenario: Page closed

- **WHEN** the owner leaves the instance and opens it again
- **THEN** the terminal is empty and offers **Open shell**

### Requirement: Keyboard and assistive technology

With focus in the terminal, keys that programs use SHALL go to the shell, including Tab, Escape and the arrow keys. Command shortcuts SHALL stay with the app and never be sent. A documented key SHALL move focus out of the terminal in each direction. Text from an input method SHALL be sent only when it is accepted. Assistive technology SHALL be able to read the visible text and the state of the shell. Changes of state SHALL be announced once, and output SHALL NOT be announced.

#### Scenario: Tab and Escape

- **WHEN** the owner presses Tab and Escape in the terminal
- **THEN** both reach the program, focus stays and the page does not close

#### Scenario: Leave the terminal by keyboard

- **WHEN** the owner presses Control-Tab or Control-Shift-Tab in the terminal
- **THEN** focus moves to the next or previous control of the page and nothing is sent

#### Scenario: Input method

- **WHEN** the owner composes text with an input method and cancels it
- **THEN** nothing is sent to the shell

#### Scenario: Screen reader

- **WHEN** VoiceOver reads the terminal
- **THEN** it gives the name, the state and the visible lines, and the hint for leaving the terminal

### Requirement: Pinned terminal engine

The terminal engine SHALL be built from released source of a fixed version. Its source, its dependencies and its compiler SHALL be checked against digests kept in this repository before they are unpacked or run. After they have been fetched, building SHALL need no network. The app itself MUST NOT download or load an engine.

#### Scenario: Changed file

- **WHEN** a fetched file does not match its digest
- **THEN** it is not unpacked, and the build stops and names the file

#### Scenario: Offline build

- **WHEN** the files have been fetched and the computer has no network
- **THEN** the engine and the app can be built

### Requirement: Terminal on macOS Macus only

Only the macOS Macus app SHALL contain the code that opens a shell. The Linux app MUST NOT contain the terminal or offer its tab. Design review SHALL show the terminal with an invented session only and open no connection.

#### Scenario: Linux app

- **WHEN** the Linux app is built
- **THEN** it contains neither the terminal engine nor the code that opens a shell

#### Scenario: Design review

- **WHEN** design review shows an open shell
- **THEN** its output is invented, and what is typed goes nowhere
