# Create a Macus instance

## Why

After a first setup the Instances page is empty, and the app cannot fill it. A connected agent cannot either, because a fresh Macus has no image and no approved place to get one. Only the `incus` command can create the first instance. That is an [open question](https://github.com/upmaru/macus/blob/952cd0af67d34cf42ecd6ec92d4ce507348a13ea/openspec/changes/add-first-run-onboarding/design.md#open-questions) in Macus.

## What Changes

- Add **Create instance** to the Instances page. It opens a form with a name, container or virtual machine, and a short list of images.
- Show the size, where the image comes from and what else the instance gets before anything is sent. One click on **Create and start** agrees to all of it, including the download.
- Send one request to the native Incus API with the certificate the app already has. Incus downloads the image, creates the instance and starts it. The app downloads nothing.
- Show the progress of the download. The owner can leave the page, hide the window or quit, and Macus goes on.
- Never send the request twice. If the answer is lost, find out from Incus what became of it, using a mark that only this request has.
- When it is done, offer to open the instance, where the terminal is.

The first version has no other sizes, projects, image sources or profiles. It does not import files, copy, configure or delete an instance, share a folder of the Mac, or cancel a download.

## Owner's choices

Each can change without changing the rest of the plan.

| # | Choice | Recommendation | Otherwise |
| --- | --- | --- | --- |
| 1 | May the app create instances? | **Yes, one at a time, after a click on a form that shows everything.** The rule in Macus must say so first. | The app keeps pointing to the `incus` command, and a fresh Macus stays empty. |
| 2 | Where do images come from? | **Only from `images.linuxcontainers.org`**, the public image server for Incus and LXC. The `incus` command uses the same one. | Our own server or a mirror. More control, but we would have to build, check and pay for the images. |
| 3 | How do you approve that source? | **Each time, on the form.** It names the server, and **Create and start** is the approval for that one download. Nothing is stored. | Approve once and store it in Macus. That needs a new setting there, and a way to take it back. |
| 4 | Does that also let agents download images? | **No.** An agent that may make changes can use an image that is already there, so it can work after your first instance. Letting agents download is a separate choice, to be planned in Macus. | One approval for both. Less to decide, but an agent could then fill the disk with downloads that you did not ask for. |
| 5 | Which images? | **Debian 13, Ubuntu 26.04 LTS and Alpine 3.25**, with Debian chosen at first. Alpine only as a container. | More, or a search through the whole server. That needs the app to read the server's list itself. |
| 6 | How big is an instance? | **Container: 5 GiB of disk, no other limit. Virtual machine: 10 GiB of disk, 2 CPUs and 1 GiB of memory.** CPU or memory limits in your default profile come first. The form shows what applies. The `incus` command can change it later. | Fields for each size. Better for experts, but three more questions for everyone. |
| 7 | Does it start at once? | **Yes.** An instance that is off is of no use to someone who just made their first one. | A checkbox. |
| 8 | Can a download be stopped? | **Not in the first version.** It harms nothing to let it finish. | A **Stop** button. Incus can do this only during the download, and may report it as stopped when it was not. |

## Capabilities

### New Capabilities

- `macus-instance-creation` covers the form, the source of images, the request, its progress and result, and what happens when any of that goes wrong.

### Modified Capabilities

- `macus-instances`: the page may offer to create an instance. The list still offers no change to an instance in it.

## Impact

**The rule in Macus must change first.** It allows the app to start, stop and restart an instance, and nothing else. That needs its own change in [`upmaru/macus`](https://github.com/upmaru/macus). The [design](design.md#what-macus-must-do) has the exact words. **No server code has to change**, because Macus already accepts this request with the app's certificate.

The change touches `crates/macus`, `crates/observation`, `crates/workspace-ui` and `crates/design-review`. Linux gets none of it. It builds on [`add-macus-instance-actions`](../add-macus-instance-actions/proposal.md) and uses its rules for a request that may have arrived.

Left for later: other sizes and projects, more images, stopping a download, deleting an instance, and a step in the first run that offers this form.
