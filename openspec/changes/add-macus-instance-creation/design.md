# Design

## Context

This design comes from reading the code of Macus at [`952cd0a`](https://github.com/upmaru/macus/tree/952cd0af67d34cf42ecd6ec92d4ce507348a13ea) and of [Incus 7.0.2](https://github.com/lxc/incus/tree/v7.0.2), the version in the current Macus image. The list of images was read on the [image server's page](https://images.linuxcontainers.org/) on 26 December 2026. **Nothing here has been run.** Points that need a real Macus are marked "to check" and are in section 6 of the [tasks](tasks.md).

What a fresh Macus has:

- A [default profile](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/Integration/guest/bootstrap.sh) with a 2 GiB disk and a network that reaches the internet.
- [4 CPUs, 4 GiB of memory and a 32 GiB data disk](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/Sources/Macus/Application/RuntimeConfiguration.swift) for everything together.
- No image. Agents have [no approved image source](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/server/lib/macus/mcp/incus_host.ex).

## Goals / Non-Goals

The owner of a fresh Macus gets a running instance without a terminal, knows before the click what will be downloaded and from where, and afterwards what happened. One click never makes two instances. Incus stays the only manager of instances and images: the app keeps no image, queue or record of its own.

## Decisions

### 1. The form

**Create instance** stands above the list, and in the empty page as its main button. It opens a page in place of the list, with **Back to Instances**.

```
[Back to Instances]
Create an instance

Name     [ debian        ]
Kind     (•) Container     ( ) Virtual machine
Image    (•) Debian 13     ( ) Ubuntu 26.04 LTS     ( ) Alpine 3.25

Size     5 GiB of disk. It can use all CPUs and memory of Macus.
Source   images.linuxcontainers.org, the public image server for Incus
         and LXC. Macus downloads the image if it does not have it yet.
Project  default

                                       [Cancel] [Create and start]
```

- **Name.** Already filled in with the name of the image, or `debian-2` and so on if that is taken. It changes with the image until the owner types. Allowed are 1 to 63 lowercase letters, digits and hyphens, starting with a letter and not ending with a hyphen. Incus allows a little more. The page says what is wrong while the owner types.
- **Kind.** A container is chosen at first: "Starts in seconds and shares the Linux system of Macus." A virtual machine: "Has its own Linux system. Slower to start and uses more memory."
- **Virtual machines** need a Mac that supports nested virtualization. Incus names `qemu` among its drivers in `GET /1.0` [only if it can run them](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/api_1.0.go) (to check on a Mac without support). Otherwise the choice is disabled: "This Mac cannot run virtual machines inside Macus."
- **The form is the confirmation.** It names everything that will happen, so no second question follows. Focus starts on the name. Enter in a field does not send. Only **Create and start** does, and it has no shortcut. Leaving the form sends nothing and forgets it.

**Reads.** When the form opens, the app reads `GET /1.0`, the default profile and the free space of the storage pool that the profile uses. It keeps the driver names, the two numbers for the space, and from the profile the root disk, the values of `limits.cpu` and `limits.memory`, the names of its other settings, and the names and types of its other devices. The rest, such as the values of other settings, is dropped while parsing, because it can hold secrets. In place of what it drops, it keeps the ETag of the profile, for decision 4. **Create and start** is disabled with "Checking Macus…" until they arrive, for at most 10 seconds. If a read fails, the form says so and offers **Check again**.

**The form cannot be sent** while the list is not current, access is missing, another creation runs, the profile has no root disk, or there is too little space. It gives the reason. If the list or access is lost while it is open, it keeps what the owner typed and can be sent when both are back. If the owner chooses another installation, the form closes.

### 2. Images and their source

| Shown | Name on the server | Container | Virtual machine |
| --- | --- | --- | --- |
| Debian 13 | `debian/trixie` | Yes, chosen at first | Yes |
| Ubuntu 26.04 LTS | `ubuntu/resolute` | Yes | Yes |
| Alpine 3.25 | `alpine/3.25` | Yes | No |

The page of the server lists each of these for ARM64. Alpine is there as a virtual machine too, but Macus's own tests [had to turn secure boot off](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/Integration/fixtures/linux-acceptance.json) for it. Whether Debian and Ubuntu start with secure boot is to be checked. If one does not, it leaves the list for virtual machines unless the owner agrees to turn it off.

- **The list and the address are part of the app.** Neither can be typed, and no reply or setting can change them. A new release of Debian needs a new version of the app. If the server drops an image, creation fails cleanly (decision 6).
- **Names, not fixed versions.** The server keeps the builds of the past 3 days, so an exact build cannot be written into the app. The same choice can give a newer build next week.
- **What protects the download.** Incus reads the server's list over HTTPS. It fetches the files [over plain HTTP first and HTTPS second](https://github.com/lxc/incus/blob/v7.0.2/client/simplestreams_images.go), and accepts them only if their SHA-256 matches the list. So nobody on the way can change an image, but they may see which one is fetched. **Whoever runs the server decides what is in the images.** The guide says both.
- **Only Incus talks to the server**, from inside Macus. The app opens no connection to it and gets no new permission. It therefore cannot say how big a download is before it starts.
- **Afterwards** Incus keeps the image until it has [not been used for 10 days](https://github.com/lxc/incus/blob/v7.0.2/internal/server/cluster/config/config.go). A second instance from the same build needs no download. It can still need the internet, because Incus asks the server which build is current.

**How the owner approves.**

| Option | Result |
| --- | --- |
| **The form names the server, and the click approves that one download** | **Recommended.** The approval is seen each time, covers only what is on the form, and leaves nothing behind to take back. |
| Approve once, stored in the app | One sentence less later. But it is a promise that only this app knows, and another client does not see it. |
| Approve once, stored in Macus | One place for the app and agents. It needs a new setting, a way to show and remove it, and a decision about agents at the same time. |

**Agents.** Macus asks its own setting when an agent wants to create an instance from a server, and by default that setting is empty. This change leaves it so. An agent that may make changes can use an image that Macus already holds, by its fingerprint. So once the owner has created an instance here, such an agent can create more of the same kind while Incus keeps the image. This answers the open question in Macus for the first version: **a fresh Macus approves no source for agents, and the owner makes the first instance in the app.** Letting agents download needs a plan in Macus with its own switch.

### 3. Size

| | Container | Virtual machine | Why |
| --- | --- | --- | --- |
| Disk | 5 GiB | 10 GiB | The profile's 2 GiB is soon full, and an image for a virtual machine [needs more](https://github.com/lxc/incus/blob/v7.0.2/internal/server/storage/drivers/volume.go). 10 GiB is what Incus uses by default. |
| CPUs | No limit | 2 | Incus would give a virtual machine 1 |
| Memory | No limit | 1 GiB | The default of Incus, and what Macus's own tests use |

- **Limits in the profile come first.** A fresh Macus sets none. If the owner's default profile sets `limits.cpu` or `limits.memory`, the new instance gets that value, for both kinds, and the form shows it in place of the one in the table: "2 CPUs and 2GiB of memory, from your default profile." The app never overrides it.
- **Space.** Macus [sets space aside](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/Integration/guest/bootstrap.sh) for the whole disk of a container at once, and Incus does not do this for the disk of a virtual machine. So 5 GiB of a container are gone from the 32 GiB, and a virtual machine can fill the disk later. A small start is better, because a disk can always grow, but not every disk can shrink.
- **Before sending**, the free space must be at least the size of the new disk, for both kinds. Otherwise the form says how much is free and how much is needed. The image needs space too, and the form says so without a number. Whether Incus reports space that is set aside as used is to be checked.
- **The disk** is the root disk of the default profile with another size. The app copies that device from the profile and changes only `size`, so a different pool keeps working.
- **Everything else in the profile** comes with it, as with the `incus` command. A fresh Macus has only the network. If the owner added devices, for example a folder of the Mac, or other settings, the form names them without values: "Your default profile also adds: projects (disk), limits.processes."

### 4. The request

On **Create and start** the button is disabled at once. The app reads the default profile and the free space again, and asks for `GET /1.0/instances/NAME?project=default`, which must answer 404. If the name is taken, the space is gone or the profile now gives something else than the form shows, the form shows the new facts and nothing is sent. If a read fails, nothing is sent either.

**The profile as a whole must be the same**, also where the form shows no value: the folder behind a disk, the pool, the network, or a setting that is only named. The app compares the ETag of the two reads. Incus makes it [from all settings, the description and all devices](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/profiles.go), and the gateway [passes it on unchanged](https://github.com/upmaru/opsmaru-incus/blob/v0.2.11/lib/opsmaru/incus/gateway/headers.ex) (to check on a real Macus). The instances that use the profile are not part of it, so a creation does not change it.

- **If it differs**, the form says that the default profile has changed, and the next click is for the profile as it is now. The form can look the same as before, since it does not show the values. A new description alone asks for another click too.
- **Without one strong ETag** the profile counts as not read. Two missing ones are never the same.
- **It stays in memory.** It is a plain hash, so someone who guesses a value could check the guess with it. The app does not show, log or save it.

**A short gap remains** between the last read and the moment when Incus reads the profile for the request. Incus takes no condition with a creation: [it checks no `If-Match` there](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instances_post.go). A change in that moment reaches the new instance unseen, except for the root disk, which the request holds itself. The app cannot close this gap.

Then it sends one request over a new pinned connection, with the app's certificate and never the owner-local credential:

```
POST /1.0/instances?project=default

{
  "name": "debian",
  "type": "container",
  "start": true,
  "profiles": ["default"],
  "source": {
    "type": "image", "mode": "pull", "protocol": "simplestreams",
    "server": "https://images.linuxcontainers.org",
    "alias": "debian/trixie"
  },
  "config": { "user.macus.request": "a new random UUID" },
  "devices": { "root": { "type": "disk", "path": "/", "pool": "default", "size": "5GiB" } }
}
```

A virtual machine also has `limits.cpu` and `limits.memory`, each only if the profile does not set it. A container never has them in the request. One function builds the body from the closed lists above, the name, the UUID, the profile's root disk and whether the profile sets a limit.

- **One request does all three steps.** With `start: true` Incus downloads, creates and starts [within one operation](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instances_post.go). A second request to start could be lost by itself.
- **The mark.** `user.macus.request` is a new UUID for each click. Incus stores `user.*` settings as they are. It lets the app tell its own instance from one of the same name that another client made. It is not secret. Programs in the instance can read it, and it says nothing about the owner. It stays on the instance.
- **A name exists once** in a project. Incus refuses a second instance with the same name, so even two requests could never make two instances called `debian`.

| What happened | What it means | What the app does |
| --- | --- | --- |
| The connection failed before the first byte was written | Not sent | Says so. The form is as it was, and the owner may try again. |
| 202 with a valid operation ID | Accepted | Follows it, decision 5 |
| Any 4xx | Refused, nothing was made | Shows the reason on the form |
| Anything else after the first byte: no answer in 15 seconds, a lost connection, any 5xx, another reply | **Unknown** | Decision 7. **Never sends it again.** |

Incus answers [500 and not 409](https://github.com/lxc/incus/blob/v7.0.2/cmd/incusd/instances_post.go) if the name was taken in the last moment. The app treats it like any 5xx, and the reads of decision 7 find the other instance.

### 5. While Macus works

The form closes and the Instances page shows one line above the list: "Creating debian. Macus is downloading Debian 13: 42 %." A long download is normal, so nothing on the page is blocked.

- **The result** comes from the operation. The app asks `GET /1.0/operations/ID/wait?project=default&timeout=30` again and again, as `add-macus-instance-actions` does. Asking is safe.
- **The progress** comes from the event stream of Incus, `GET /1.0/events?type=operation&project=default`, a WebSocket like the ones the terminal uses. Incus writes the text `rootfs: 42% (3.10MB/s)` into the operation, and `wait` returns it only at the end or after 30 seconds. Asking every second instead would fill the access history. The stream also carries operations of other clients, which can hold commands and secrets, so the app reads the ID first and drops all others unread. It keeps the percentage and the speed. If the stream fails or the text looks different, the line says "Macus is downloading Debian 13" without a number, and the result is not affected.
- **After the download** the line says "Macus is creating debian." Before the first number it says "Macus is getting Debian 13 ready." If a percentage has not changed for 2 minutes, it adds "The download has not moved for 2 minutes."
- **No time limit.** The app follows the operation as long as Macus says that it runs. If no answer comes for 10 minutes, the result is unknown.
- **One creation at a time**, apart from the one action that `add-macus-instance-actions` allows. So another instance can be stopped during a long download. The new one appears in the list, stopped, before it is complete. Until the operation ends, its page offers no action and no shell: "Macus is still creating this instance."
- **Leaving the page or hiding the window** changes nothing. **Quitting** does not stop Macus either. Nothing is saved, so the next launch shows the instance when it is in the list, and no progress.
- **There is no Cancel.** Incus can stop such an operation only while files are being fetched, and reports it as cancelled [without waiting for the work to end](https://github.com/lxc/incus/blob/v7.0.2/internal/server/operations/operations.go).
- **Losing access or choosing another installation** ends the following with an unknown result. Nothing is ever sent to the other installation. The line says that it was in the installation selected before.
- **A screen reader** hears each step once: started, creating, done, failed, unknown. It does not hear percentages. The bar has its value for whoever asks.

### 6. Afterwards

| Operation | The instance, read once | The page says |
| --- | --- | --- |
| Success | Not needed | "debian was created and started." with **Open debian**. For a virtual machine: "It may still be starting." |
| Failed | None | "debian was not created." with the message from Incus, and **Back to the form** with the same entries |
| Failed | There, with this request's mark | "debian was created but did not start." with the message, and **Open debian**. **Start** is on its page. |
| Failed | There, with another mark or none | "debian was not created. Another client made an instance with this name." |
| Failed | The read fails | "Creating debian failed." with the message, and that the list shows whether it exists |

- **Open debian** opens the instance page. The terminal is in its second tab. The app opens nothing by itself, because the owner may be doing something else by then.
- **What a failure leaves.** Incus removes the unfinished instance and an unfinished download. A finished download stays, so the next try is quicker. If only the start failed, the instance stays.
- **Messages from Incus** can name paths and addresses. They are shown on screen only, shortened and cleaned, and never logged or announced. The app does not guess a cause from the words. Under each failure it says: "Check that this Mac is online and that Macus has free space."
- **Unwanted instance.** The app cannot delete one. The page and the guide name `incus delete`.

### 7. When the result is not known

This happens when the answer to the request or the end of the operation is lost. Incus forgets an operation [5 seconds after it ends](https://github.com/lxc/incus/blob/v7.0.2/internal/server/operations/operations.go). The app sends nothing again. It reads the running operations first and the instance second, so that an operation that ends in between is not missed. The first row that fits decides:

| What Incus shows | What it means |
| --- | --- |
| A running operation that creates an instance with this name | It may be this request or another client's. The app follows it, and the mark decides at the end. |
| An instance with that name and this request's mark | It was created. The app did not see the end, so it says: "debian exists. Macus did not say whether everything worked." The status comes from the list. |
| An instance with that name and another mark or none | This request made nothing |
| None of these | "Macus does not show debian. The app did not send the request again." |

`GET /1.0/operations?recursion=1&project=default` gives the running operations. Only the ID, kind, status and instance names are kept. A shell or another action on an instance of that name does not count. In the last row the request may still be on its way, so the app reads once more after 15 seconds. Then the owner can go **Back to the form**. A new click is a new request with a new mark, and because a name exists only once it can never lead to a second `debian`. The form keeps the name for that reason and says so.

If the app cannot read at all, the line stays at "It is not known whether debian was created" and the list shows it once it is current.

### 8. Where the code lives

`crates/macus` gets the reads, the request, the event stream and the task that follows the operation. `crates/observation` gets the lists of images and sizes, the rules for names and the states, with no network code. `crates/workspace-ui` gets the form and the line, from supplied data and functions. `crates/design-review` shows every state with invented data. The Linux app and design review contain no request, and the isolation check gets a marker for it. No new dependency or permission is expected.

**Texts that change.**

| Where | New text |
| --- | --- |
| Instances, empty | "There are no instances yet." with **Create instance** |
| Instances page | "Open an instance to start, stop or restart it. Use the incus command for other changes." stays, with **Create instance** beside it |
| Connect to workloads | "… This app uses it to show instances, to create one, and to start, stop or restart one when you confirm." |

The first run ends on this page today, so its empty state is where a new owner meets the button. A step for it in that flow can come later.

## What Macus must do

**First, the rule.** Macus says that its app may start, stop and restart one instance and nothing else. A change in `upmaru/macus`, for example `allow-app-instance-creation`, has to add creation. It must be merged before the desktop starts to build.

- **`AGENTS.md`**, in the sentence about what the app may change. New words are bold:

  > …and a start, stop or restart of one instance that the owner confirmed, **and the creation of one instance from an image that the owner chose and confirmed together with its source,** sent through native `/1.0`, it changes nothing by itself.

- **`native-app`, "Read-only boundary".** Take creation out of the list of things that the app must not do, and add:

  > The application MAY create one instance in the `default` project after the owner confirmed its name, type, size, image and image source on one page. The source MUST be one that is built into the application. It SHALL send one request through native `/1.0` with its own certificate, MUST NOT send it again without a new confirmation, and MUST NOT approve an image source for any other client.

  The scenario "No other workload controls" drops "create" for the Instances page and keeps it for the view of an instance.

- **`add-native-app`**, Non-Goals: "create" gets the same note that start, stop and restart have.
- **`add-first-run-onboarding`**, Open Questions: the first one gets its answer from decision 2 above.
- **Other changes that modify "Read-only boundary"** must keep this exception, as they do for the three actions.

**Nothing in the server has to change.**

| Needed | State today |
| --- | --- |
| The app's certificate may send `POST /1.0/instances` | [Yes](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/server/lib/macus/proxy/host.ex). A certificate with the `incus` scope has full access. "The app creates nothing" is a promise of the app, not a barrier. |
| The gateway passes on a server named in the request | [Yes](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/docs/server.md#native-incus), for native clients. The approved list applies to agents on `/mcp` only. |
| Create and start in one request | Yes. The gateway offers `instance_create_start`. |
| Events and long waits | Yes. Incus pings the event stream, and a wait of 30 seconds stays below the limit of 60 seconds without a byte. |
| The live list handles a failed creation | [Yes](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/server/lib/macus/live/instances.ex). It reads the instance again when an operation fails. |

A server test with fixtures should pin the first three, so that a later change to the gateway cannot break them unseen.

**Later, exOS.** Macus plans to send `/1.0` [through exOS](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/openspec/changes/route-workloads-through-exos/design.md) in its stage 3. exOS could then refuse a creation or a source. That arrives as a refusal, and the form shows it. The change in Macus should add one creation from the app to the checks of that stage, and one with exOS stopped, where 503 must not lead to a second request.

**Separately, agents.** An approved source for agents needs its own plan in Macus: a stored setting that the owner turns on, shown where agents get their access, off by default. This change neither needs nor contains it.

**Access history.** A creation shows as reads, one `POST /1.0/instances` with 202, one event stream and one or more waits, all with the app's certificate. The history holds no request body, so no row shows the image. The name of the new instance is in the paths of the reads.

## Risks

- **The image server is outside our control.** It can be down, drop an image or serve a bad one. Owner's choice 2 accepts this, as every user of the `incus` command does. A failure is clean, and nothing else depends on the server.
- **A download fills the disk.** The check before sending covers the instance and not the image, whose size the app does not know. Incus then fails and cleans up.
- **Virtual machines can promise more disk than there is.** Their space is not set aside. The check limits this at the moment of creation only.
- **The profile changes between the last read and the request.** Decision 4 says what is left of this.
- **Something changes behind a name in the profile.** The ETag covers the profile and not what it points to: the files in a folder, or the settings of the network, the pool and the project. The app does not compare those.
- **A name taken between the check and the request.** Incus refuses it, and the mark shows whose instance it is.
- **The app must be updated for new images.** Accepted for a list of three.
- **Incus changes its behavior.** The start in one request, the progress text, the 5 seconds and the clean-up come from 7.0.2. Section 6 of the tasks is repeated when the Macus image moves to another version of Incus.

## Migration

None. Apps that are already connected keep their certificate, which allows this today. The new text on Connect to workloads is shown to new owners, and the form itself tells everyone what it does.
