# Tasks

Implementation starts after the owner approves this plan and answers its choices, and after the rule in `upmaru/macus` is merged. Sections 1 and 2 are one pull request, section 3 another. Sections 4, 5 and 6 are recorded apart from each other.

## 1. Rules and requests

- [x] 1.1 Confirm that the rule from "What Macus must do" is merged in `upmaru/macus`, and record its revision here. Verify that its words allow what this change does and nothing more. Merged with [upmaru/macus#138](https://github.com/upmaru/macus/pull/138) as [`215cea4`](https://github.com/upmaru/macus/tree/215cea4ac0b9e48c611cf6a8621611a93b976bcc). It allows one creation in `default` after one page showed its name, type, size, image and source, from a source built into the app, with one request that is not repeated, and no source approved for another client.
- [x] 1.2 Add the images, sizes and rules for names to `crates/observation`. Test each image with each kind, the free name with none, one and many taken, every rule for a name at its limits, and that an accepted name is one that Incus accepts.
- [x] 1.3 Add the reads of decisions 1 and 4 to `crates/macus`. Test a profile with no root disk, a root disk with another name and pool, more devices and none, each limit set and not set, other settings, Incus with and without `qemu`, too little space at the exact limit, and a failed, slow, cut and too large reply. Put marker values in all other fields and verify that no log, debug output or error holds them.
- [x] 1.4 Add the request. Use a local TLS server with synthetic replies. Verify the exact path and body for each image and kind, a new mark for each click, that only `size` differs from the profile's disk, that a limit is sent only for a virtual machine whose profile does not set it, that the pin and certificate are used, and that the owner-local credential never appears.
- [x] 1.5 Send it at most once. End the connection before the first byte, after it, after the whole request and during the reply. Return every 4xx, 500, 502, 503 and 504, a redirect and a 202 without a valid ID. Count the requests at the server and verify the meaning given in decision 4 for each.
- [x] 1.6 Compare the whole profile before sending ([#86](https://github.com/upmaru/opsmaru-desktop/issues/86)). Behind the same names, change the source and path of a disk, the pool and size of the root disk, the only network, a setting and the description. Verify for each that nothing is sent, that the notice is the general one, that the old click stays used, and that the next one sends one request with the new root disk. Verify that an unchanged profile is sent once, that a missing, empty, weak or repeated ETag counts as not read, and that the ETag reaches no request, output or file.

## 2. Following and finding out

- [x] 2.1 Follow the operation. Test success, a failed download, a failed start, a lost wait, an hour of running, 10 minutes without an answer, a hidden window, lost access, another installation and quitting. Verify that no case leads to a second `POST`.
- [x] 2.2 Read the progress from the event stream. Test the text of Incus 7.0.2, unknown text, no stream, a stream that ends, one that stands still for 2 minutes, and events of other operations with marker values. Verify that the markers are kept nowhere and that the result never depends on the stream.
- [x] 2.3 Find out an unknown result. Test every row of decision 7, a mark of another request, an operation of another client that creates the same name, a shell in an instance of that name, an operation that ends between the two reads, a request that arrives late, and reads that fail. Verify that the page claims an instance only with the right mark.
- [x] 2.4 Verify every row of decision 6, that a creation and an action on another instance can run at once, and that the new instance offers no action and no shell until the operation ends.

## 3. Page

- [x] 3.1 Add **Create instance** and the form. Test the empty page, each reason why the form cannot be sent, the name that follows the image until the owner types, focus, tab order, accessible names, that Enter in a field sends nothing, and that a double click sends one request.
- [x] 3.2 Add the line with progress and the results. Test every text, one announcement for each step and none for percentages, the line after leaving and returning, **Open**, and **Back to the form** with the same entries.
- [x] 3.3 Change the texts of decision 8, the README, the workspace guide and `docs/macus.md`. The guide says where images come from and what protects them, what a size means and how to change it, what an unknown result means, how to delete an instance, and how a creation looks in the access history.
- [x] 3.4 Add review scenarios with invented data for the form, each reason, each step and each result. Check them at 960 × 640 and 800 × 540 in both themes and with Increase Contrast.

## 4. Boundaries and client checks, fixtures only

- [x] 4.1 Extend the isolation check so that the Linux app and design review contain no creation request. Verify that the shared crates have no Incus path in them, that the app has no connection to the image server, and that no permission or unexpected dependency was added.
- [x] 4.2 Run every check in `README.md` on Apple Silicon and x86-64 Linux, plus the candidate checks. Record revisions and results in `docs/macus.md` as fixture evidence.

## 5. Packaged app and native window, without a real Macus

- [ ] 5.1 Start the packaged app with a temporary home and an empty state directory. Verify that it offers no creation and sends no request.
- [ ] 5.2 In the native design review on macOS, fill in the form, cancel it, and reach progress, success, each failure and an unknown result, with VoiceOver and with the keyboard alone. Record the OS and revision.

## 6. Isolated Macus, only with the owner's explicit OK

This downloads images. Use a temporary home, an isolated state directory and instances made for this. Never use the owner's installation. Record the hardware, OS, revisions, Incus version and redacted results apart from sections 4 and 5.

- [ ] 6.1 On a fresh Macus, create each image as each kind that the form offers. Record the size and time of each download, the time to start, and whether each virtual machine starts with secure boot on. Open a shell in each.
- [ ] 6.2 Record the progress text of a real download and of the steps after it. Leave the page, hide the window and quit during a download, and compare what the app then shows with `incus list` and `incus operation list`.
- [ ] 6.3 Compare the free space that Incus reports before and after a container and a virtual machine. Fill the disk so that a creation fails, once during the download and once after it, and record what is left behind.
- [ ] 6.4 Cut the network of the isolated Macus during a download. Stop the server and cut the app's connection before, during and after the request. Verify from the access log that there is one `POST` for each click, and compare each unknown result with what Incus holds.
- [ ] 6.5 Create an instance with the same name from the `incus` command between the check and the request, and again during the download. Verify that the app never claims it.
- [ ] 6.6 On a Mac without nested virtualization, verify that virtual machines are not offered and that a container works.
- [ ] 6.7 With a token that allows changes, let an agent create an instance from the image that is now there, and verify that a download by the agent is still refused.
- [ ] 6.8 Read the rows in the access history and compare them with the design. Remove the app's access during a download and check the page.
- [ ] 6.9 Read the default profile twice through the gateway and verify that both replies have the same ETag, also after a creation. Then change the folder of a disk while the form is open, and verify that the first click sends nothing and the second one sends one request.
