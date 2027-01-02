# Changelog

The Interface's changes, one section per release, newest first. The
Interface begins with this release; there is nothing before it.

## Unreleased

## [2.4.0-rc.2] (2027-01-02)

The second release candidate of the Interface 2.4. Its pages share one menu now, with the same entries in the same order; beside that nothing changed since v2.4.0-rc.1. It is for hosts you can do without: 2.3 is the version for the others. The API number is 2, as in 2.3.2.

**Which industry:** Industry v2.4.0-rc.2 will bring this version, and is not out yet. You install nothing here yourself: you update industry once it is out, and its page will have the steps. The factories stay on tehas v2.4.0-rc.1: there is no newer candidate of it.

**Upgrade steps:** None of its own. When industry's update starts the Interface's program anew, everyone is signed out and signs in again.

**What moves on the pages:**

- Your name and Sign out stand at the right of the menu, on each page that has it. In v2.4.0-rc.1 three pages had them, in a second bar.
- Releases stands in a row below the menu, on the pages of its factory, beside the overview, the milestones, its chat where it has one, and the dashboard. Opened from there the page has the menu. A bookmark from v2.4.0-rc.1 opens it without, as before.
- "Room" is gone from the menu: it led to a page that says that the room is not available. An annex's own way to its room stays, as Obeya's does. The address `/room` works as before.
- From four factories on they stand in one list.

**What was tried:** The tests of this repository, all of them, in a browser too. They open each kind of page over a stand-in of industry, hold the menu on each to the same entries in the same order, and sign out from each.

**What was tried with v2.4.0-beta.1 and the alphas** stands on [the page of v2.4.0-rc.1](https://github.com/tehas-app/tehas-interface/releases/tag/v2.4.0-rc.1).

**Not tried:** this version on an installed industry, which has to be out first; the whole test chain of tehas, which is run once with industry v2.4.0-rc.2 before the final v2.4.0; more than one person at the pages at once on an installed industry; a second factory there; and a phone in a person's hand.

What does not work yet:

- When a factory's status is old, or it did not answer, the number of running cycles on the dashboard is the last one known, and the page does not say so beside the number. It says beside the factory's name that something is wrong.
- While industry's workshop does not answer, a page of a factory, of its chat or of a ticket shows who is signed in a line of technical text with the number 502, and the dashboard names a command that does not help then. Wait, or look at the workshop's service on the host. Once the workshop answers again, load the page anew.
- "Sign in" in the menu does not bring you back to the page that you came from: after it you stand on a page that offers the sign-in once more. You are signed in; go on by the menu (tehas-app/tehas-interface#272).
- On a factory's own host the logo leads to a page that is not found. "Industry" in the menu leads to the front page (tehas-app/tehas-interface#272).
- The list of factories closes by its own button, and not by the Escape key.
- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- **The pages share one menu, with the same entries in the same order** (tehas-app/tehas-interface#270): Industry, Chat, your factories and what annexes add. From four factories on they stand in one list. Your name and the button to sign out stand at the right of it, or, without a sign-in, the way to sign in. Three short notices have no menu, as before: that a sign-in failed, that the server has no place free, and that your rights are still being checked.
- **The pages of one factory have a row below the menu:** the overview, its milestones and releases where it has them, its chat where it has one, and its dashboard. Releases stands there, and not in the menu. The front page has its sections in that row, and the chat its factories.
- The page of the releases has the menu when you open it from that row. Its address ends in `?menu` then. At the address without it, which the dashboard shows in a frame, the page has no menu, as before: a bookmark that you have opens it so.
- The menu has no entry "Room" of its own any more: it led to a page that says that the room is not available. An annex's own way to its room stays where it was, as Obeya's does, under the annex's name. The address `/room` works as before.
- **For whoever writes an annex:** an entry of your list that is called "Room" and leads to `/room` is shown now. One to the milestones or the releases of a factory stands in the row of that factory, under your title, and not in the menu, where your annex is on for the factory and the factory has milestones. One to the releases of a factory with milestones that your annex is not on for is not shown, as before. The numbers that order the menu stay: 200, 500 and 600 are kept free, though the menu has no entry of its own there.

## [2.4.0-rc.1] (2027-01-02)

The first release candidate of the Interface 2.4. Its pages and its API are those of v2.4.0-beta.1: between the two no line of a program changed. It is for hosts you can do without: 2.3 is the version for the others. The API number is 2, as in 2.3.2.

**Which industry:** Industry v2.4.0-rc.1 will bring this version, and is not out yet. You install nothing here yourself: you update industry once it is out, and its page will have the steps.

**Upgrade steps:** None of its own. When industry's update starts the Interface's program anew, everyone is signed out and signs in again.

**What was tried since v2.4.0-beta.1:** On 1 January 2027 industry v2.4.0-beta.1, which brings the Interface v2.4.0-beta.1, was installed on an empty Ubuntu 26.04 machine with one factory. On 2 January a person signed in there with their own GitHub account and saw the front page with the factory. One issue of that factory went from its label to a pull request, which the same person merged at GitHub.

**Tried with the two programs of industry v2.4.0-alpha.6:** the presses, the three addresses of a ticket, an annex's view and the refusals, with a made-up factory and a made-up sign-in. [The page of v2.4.0-beta.1](https://github.com/tehas-app/tehas-interface/releases/tag/v2.4.0-beta.1) says which. The code of the pages is the same, and they were not done again.

**Not tried:** a day of use, for one was still running when this version was made; the page of a running cycle and its console on an installed industry; more than one person at the pages at once on an installed industry; a second factory there; and a phone in a person's hand. The whole test chain was not run on 2.4 yet; it is run before the final v2.4.0.

What does not work yet:

- When a factory's status is old, or it did not answer, the number of running cycles on the dashboard is the last one known, and the page does not say so beside the number. It says beside the factory's name that something is wrong.
- While industry's workshop does not answer, a page of a factory, of its chat or of a ticket shows who is signed in a line of technical text with the number 502, and the dashboard names a command that does not help then. Wait, or look at the workshop's service on the host. Once the workshop answers again, load the page anew.
- The front page, the chat and a ticket's page show two bars, one above the other, as in 2.3. Both work, and the button to sign out is in the lower one.
- On a phone the button to sign out can stand past the edge of the chat's page.
- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- None since v2.4.0-beta.1, but for the version.

## [2.4.0-beta.1] (2027-01-01)

The first beta of the Interface 2.4. Its aim is that every page works with the API of industry 2.4. Of that API nothing goes or changes until the final; a call or a field may still be added. Run it on a host you can do without: 2.3 is the version for the others. The API number is 2, as in 2.3.2.

**Which industry:** Industry v2.4.0-beta.1 comes with this version. It is released right after it.

**Upgrade steps:** None of its own. It comes with industry.

**What was tried:** The two real programs of industry v2.4.0-alpha.6, the workshop and `industry-interface`, which holds the same page code as this version, ran side by side on a machine of ours, and a real browser opened the pages: the dashboard, the sign-in, the Room without an annex, a factory's page, its milestones and releases, the chat, and a ticket on each of its three addresses. It did so as nobody, as a person who works with the factory, as one who may only read, and as one who may not read the repository, who sees nothing of the factory. The factory was read over HTTPS and by MCP; it was fresh, old, paused, drained and silent. These presses did what they say: a message in the chat, an answer to a question, taking control from another window, moving a ticket in the queue and back, to the top, hold, release, a note in the logbook, pulling an epic into a milestone, and signing out, which ends the session on every address. A press that came from another site was refused each time. In a guest machine an annex of our own making gave the menu a view, which opened in its page and asked its annex; where the annex answered 429, 500, 502 or 503, broke off, sent too much, or got more calls at once than have a place, the view was told so and worked again afterwards. Each program was stopped and started again; that signs everyone out, as before.

**What was a stand-in:** The programs and the browser were real. The factory, its status, GitHub, the sign-in and the annex were made up by us, and in that run the programs were on no installed host and under no systemd unit.

**With a real factory:** On an installed industry v2.4.0-alpha.6, which reads a real factory over HTTPS, the same browser opened each of these pages as a visitor who is not signed in. Each asked the visitor to sign in and named no factory, and seven calls of the API answered such a visitor that a sign-in comes first.

**What was not tried:** There was no sign-in on that installation. So the pages that a person sees after signing in were not seen there, and no button was pressed. Both were tried with the made-up factory alone.

What does not work yet:

- When a factory's status is old, or it did not answer, the number of running cycles on the dashboard is the last one known, and the page does not say so beside the number. It says beside the factory's name that something is wrong.
- While industry's workshop does not answer, a page of the chat or of a ticket shows a line of technical text with the number 502, and the dashboard names a command that does not help then. Wait, or look at the workshop's service on the host. Once the workshop answers again, load the page anew.
- On a phone the button to sign out can stand past the edge of the chat's page.
- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- A minor version of 2.x has at most one patch release now, its .1, such as 2.4.1 after 2.4.0. Security fixes come with that one or with the next minor version, so run the newest release; 2.3 and older get no fixes. `SECURITY.md` says so.

## [2.4.0-alpha.3] (2026-12-30)

The third alpha of the Interface 2.4, for those who build an industry with it. Do not run it on a host you need: 2.3 is the version for that. The API number is 2, as in 2.3.2.

**What is not met:** No released industry comes with this version. Industry v2.4.0-alpha.3 comes with v2.4.0-alpha.1, so nobody can try this one on a host yet.

**Upgrade steps:** None. There is nothing to do on a host.

**What was tried:** The newest commit of industry's 2.4 line was built with this version. Its two real programs, the workshop and `industry-interface`, ran side by side on a machine of ours, in folders of their own, and a real browser opened their pages: signed out, signed in, the landing page, a factory's page, the Room, which had no annex to fill it, and the chat with its queue. Each program was stopped and started again; that signs everyone out, as before. The published package of industry v2.4.0-alpha.3 was started beside this version too: the program refuses it, says both versions and ends with exit code 78, as it is meant to.

**Not tried:** No real run was made. This version was on no installed host and under no systemd unit, and nobody signed in with GitHub: the factory, its status and the sign-in were stand-ins of ours. Many large files at once, which is what the changes below are about, were asked for by our own tests alone.

What does not work yet:

- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- What 2.3.2 brought to visitors is in the 2.4 line with this version, and was not in 2.4.0-alpha.2: a visitor who is not signed in can be told 429 or 503 for a page of a public factory, or for a file of the program, that is larger than 64 KiB, while many of these are still on their way. The answer names a moment to try again (tehas-app/tehas-interface#26).
- Somebody who is signed in has a limit of their own now for the large files of the program, those above 64 KiB. Who has 64 of them still on their way waits up to thirty seconds for the next one and can then be told 429, or 503 where all places for such files are taken. The answer names a moment to try again (tehas-app/tehas-interface#26).

## [2.4.0-alpha.2] (2026-12-30)

The second alpha of the Interface 2.4, for those who build an industry with it. Do not run it on a host you need: 2.3 is the version for that. The API number is 2, as in 2.3.1.

**What is not met:** No released industry comes with this version. Industry v2.4.0-alpha.3 comes with v2.4.0-alpha.1, so nobody can try this one on a host yet.

**Upgrade steps:** None. There is nothing to do on a host.

**What was tried:** Industry's commit of v2.4.0-alpha.3 was built with this version. Its two real programs, the workshop and `industry-interface`, ran side by side on a machine of ours, in folders of their own, and a real browser opened their pages: signed out, signed in, the landing page, a factory's page, the Room, which had no annex to fill it, and the chat with its queue. Each program was stopped and started again; that signs everyone out, as before. In the queue the new sentence stands where the published version says that every lane is busy or nothing can start. The published package of industry v2.4.0-alpha.3 was started beside this version too: the program refuses it, says both versions and ends with exit code 78, as it is meant to.

**Not tried:** No real run was made. This version was on no installed host and under no systemd unit, and nobody signed in with GitHub: the factory, its status and the sign-in were stand-ins of ours. It comes to a host only with an industry that is built with it.

What does not work yet:

- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- The queue in the chat says why it shows no next start, where industry does not know
  which slots are free: the factory's status is old, or does not say all of its running
  cycles. It said until now that every lane is busy or nothing can start (#248).
- The record of a factory's queue takes `busy_unsure`: the count of running cycles is not
  sure. A record without it is read as before (#248).
- A program that may open fewer files than the service unit gives it serves fewer connections, and
  now most kinds of work have fewer places too: pages, live pages, presses and passed-on calls by as
  much, and the files of views by more. The places for visitors who are not signed in come to three quarters of the
  connections at the most, at every size. Signing in keeps an eighth of them for each of its two steps, up to the places it
  has in a whole program. With the unit's 4096 files nothing changes.
- The landing page's links to a factory's dashboard and chat keep the port of the sites'
  own address, `[workshop] url`, for people who come through the host's proxy. They lost
  it in 2.3.0, 2.3.1 and 2.4.0-alpha.1 (#237).
- The calls between industry and the Interface's program are written down, in
  `api/inside-calls.txt`, and held by a test. From the first beta none of them goes or
  changes until the final; a call or a field may still be added.
- The crates: `Mount` of `tehas-interface-program` has a new field, `size`, and
  `SignIn::new` of `tehas-interface-auth` takes a `Size` beside what it is given. `Size::WHOLE`
  of its module `places` is the size as before. `Slots` of `tehas-interface-model` has the new
  field `busy_unsure`.

## [2.4.0-alpha.1] (2026-12-29)

The first alpha of the Interface 2.4, for those who build an industry with it. Do not run it on a host you need: 2.3 is the version for that. The program draws the pages of 2.3.1. The API number is 2, as in 2.3.1.

**What is not met:** The aim of this alpha is an industry without page code of its own. Industry still has its old web server, which its tests alone reach, and it goes in a later step.

**Upgrade steps:** None. No released industry comes with this version, and there is nothing to do on a host.

**What was tried:** By our own tests, with a made-up industry, the pages and the served files held to a record byte for byte. Also with a real one: a commit of industry's 2.4 line was built with this version, and after small edits of four of its tests, each about the Interface's version or its lists, all tests of its workshop, of its pages and of its start of this program passed. In those tests the workshop and this program ran side by side, and made-up people signed in with a stand-in for GitHub.

**Not tried:** No real run was made. This version was not on a host and in no new installation, and no person has signed in or pressed a button on it.

What does not work yet:

- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- An element shows the HTML that a plugin's run wrote (`plugin-html.render.js`). It
  cleans the HTML with the browser's own `setHTML()`, or DOMPurify where a
  browser has none, holds what is left to the HTML list of tehas-standard once
  more, and shows it in a root of its own inside a box that clips. A new output
  keeps the focus, the opened parts and the place, and waits while text is
  selected. No page uses it yet.
- The test pages of the views run in Firefox and WebKit too, in a job of their
  own on each pull request.
- The files that the jigs write, the Python scripts and the shell scripts are
  checked on each pull request from a branch of this repository, in two jobs,
  `jigs` and `types`.
- The record of the files copied from industry, `sync.toml`, names industry 2.3.1. The
  117 files that industry has no more are this repository's own.
- The poll of an annex's view list reads the status of an answer before its body. An
  error with a large body no longer takes the last good list away at once.
- The crates: in `tehas-interface-pages` a `Declared` feature has a `name`, and no
  `feature` and no `default`; of the states `Experimental` is new and `Retired` is
  gone; `State::has_flag` is new.

## [2.3.2] (2026-12-30)

A patch of the Interface 2.3, with one change. It is made for industry 2.3.5, which is released after it. The API number is 2, as in 2.3.1.

**What was tried:** By our own tests, with tehas-factory 2.3.4, industry 2.3.5 and this version of the Interface together, before any of them was published: industry's whole check with this Interface in it passed, but for one check, named below. Its tests that bring the settings and the state of 2.1 and 2.2 to it, and those of 2.2 back again, were among them. Of tehas-factory only the adapter ran, from a package built by hand, and it reached no code host. The moves of a factory between 2.3.3 and 2.3.4, there and back, were tried on a stand-in for the factory. The whole check of this repository passed too, with a browser.

**Not tried:** This version ran on no host and beside no running factory, and no person used it. The three were put together from packages built by hand and from a local copy, not from the signed releases, so an upgrade by its own download and signature is not tried. One check of industry was red for the same reason: it asks for the published releases of tehas-factory 2.3.4 and of this version. Many real visitors at once, which is what the change of this version is about, were made by our tests alone. An arm64 host is not tried.

If you take it:

- On a host there is nothing to do here. The program comes with industry's own release, and industry's page has the steps.
- Whoever builds with the crates has nothing to change.

What does not work yet:

- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- A visitor who is not signed in can be told 429 or 503 for a page of a public factory, or for a file of the program, that is larger than 64 KiB, while many of these are still on their way. The answer names a moment to try again. An open page asks again for its data by itself; where a script of it was refused, load the page again. Nothing changes for people who are signed in (tehas-app/tehas-interface#26).

## [2.3.1] (2026-12-28)

A patch of the Interface 2.3. It comes with industry 2.3.1, and only that pair fits together. The API number is 2, as in 2.3.0.

**What was tried:** By our own tests, with the 2.3.1 of tehas-factory, of industry and of the Interface together, before any of them was published: industry's whole check with this Interface in it passed, its tests on the settings and the state of 2.1 and 2.2 among them. No person signed in or pressed a button in those tests. On a test machine, with the packages of industry and tehas-factory laid in by hand before they were published: industry up from the published 2.3.0 while a cycle worked, then the factory, one new ticket from its filing to its merged pull request, and both back to the published 2.3.0. One person signed in there on 2.3.1 and closed two tickets from Obeya's room, one as completed and one as not planned. The model was a program with set answers.

**Not tried:** Nobody has replied to the planner, whose form changed in this version, or answered its question, pressed Start, Blueprint, Refine or Retry, withdrawn a ticket, taken one off the queue, applied a plan of Auto release or released a prepared release. The upgrade to 2.3.1 by its own download and signature, a real model, a big project and an arm64 host are not tried either.

If you take it:

- On a host there is nothing to do here. The program comes with industry's own release, and industry's page has the steps.
- Whoever builds with the crates finds what changed in them below.

What does not work yet:

- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- When a page's question to industry about the annexes fails within a second, because the connection broke or industry had an error, the page asks once more. A good second answer brings the annexes' entries into the menu.
- The module `presence` is out of the crate `tehas-interface-auth`. Nothing used it.
- The crates: `gate` of the trait `Seats` in `tehas-interface-program` takes the address to come back to as well, and `SignIn::gate_back` in `tehas-interface-auth` is new.
- The words of a reply to the planner and of the reason for a hold stay when the ticket's page is loaded again before they are sent. The browser's tab keeps them, for the one account and the one ticket. They go once the press was taken, and stay when it was refused or no answer came. After a press without an answer a page that was loaded again does not say that it may have been done: look at the ticket before you send the words again. Not now takes the reason for a hold away too. A reply that was written for another question than the one that waits still asks before it is sent. When the page is refused further news of the ticket, it says of a written reply whether the tab keeps it.
- What is sent to a plugin's view is held to its size limit in every case: an output or an answer that cannot be measured is refused.
- Whoever opens the page of an annex's view by its address and has to sign in first comes back to that address with its query, so the room of Obeya opens for the factory that the address names. A query that is no plain part of an address, or makes it longer than 512 characters, is left out.

## [2.3.0] (2026-12-28)

The first release of the Interface: the pages for people of a tehas industry, as a program of its own. It comes with industry 2.3.0, and only that pair fits together. It has the features of 2.3.0-rc.2; no line of the program has changed since, but the version. The API number is 2.

**What was tried:** With the published 2.3.0-rc.2 of industry, by us and with nobody signed in: a new installation, an upgrade from industry 2.2.3, and the way back to it and up again. On 28 December 2026 one person went through the pages by hand, on a new installation of the published 2.3.0-rc.2 of industry. They signed in with GitHub, wrote in a factory's chat and had an answer, moved, held and released a ticket, added a line to its logbook, opened the page of the factory, the factory's Releases page and Obeya's room, and signed out. In that room a script then did under their sign-in what buttons there do: a ticket was filed, held, commented on, changed and moved, and a version bump opened its pull request; closing the ticket did not go, a known issue of industry. The model was a program with set answers, there and in our own runs.

**Not tried:** In the round by hand nobody opened a factory's Milestones page outside Obeya's room, or pressed Start, Blueprint, Refine or Retry, replied to or answered a question of the planner, withdrew a ticket, took one off the queue, applied a plan of Auto release or released a prepared release. Nobody has tried a real model, a big project or an arm64 host.

If you take it:

- On a host there is nothing to do here. The program comes with industry's own release, and industry's page has the steps.
- Whoever builds with the crates finds what changed in them below, under each version before this one.

What does not work yet:

- **A ticket cannot be closed from Obeya, as in 2.2.3.** Obeya says "GitHub refused it.", but GitHub was not asked, and nothing on the ticket changes. Close the ticket on GitHub. The ticket's own page has no button to close it.
- With an industry of another API number, or that was built with another version of the Interface, the program stops at its start, with exit code 78.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page is loaded again before they are sent.
- Who opens the address of a view, such as Obeya's room, and has to sign in first comes back without its factory. Open the address once more.
- When industry answers slowly, an entry of an annex can be missing from the menu.

## [2.3.0-rc.2] (2026-12-27)

The second release candidate of the Interface for 2.3. It has the features of
2.3.0-rc.1 and a little less code. The API number is 2, as in 2.3.0-rc.1.

The program needs an industry that is built with this version: 2.3.0-rc.2 of industry.

It is a candidate, for a test host. More tests follow before 2.3.0.

**What was checked:** the automatic tests and the whole check of the repository pass. An
upgrade from industry 2.2.3 to a build of 2.3.0-rc.2, with this program in it, is running
on a throwaway virtual machine. Its result will stand on the
[page of this release](https://github.com/tehas-app/tehas-interface/releases/tag/v2.3.0-rc.2).

**Not tried yet with this version:** nobody has signed in through its pages or pressed a
button on them, and the published package of industry was not used. What people did with
2.3.0-rc.1 stands under that version in the
[changelog](https://github.com/tehas-app/tehas-interface/blob/v2.3.0-rc.2/CHANGELOG.md).

If you take it:

- On a host there is nothing to do. The program comes with industry's own release, and
  only that pair fits together.
- Whoever builds with the crates finds what changed in them below.

What does not work yet:

- With an industry of another API number, or that was built with another version of the
  Interface, the program stops at its start, with exit code 78.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When industry answers slowly, an entry of an annex can be missing from the menu.

### Changes

- `landing_page` is out of the crate `tehas-interface-pages`; `landing` draws the page (tehas-app/tehas-interface#61).

## [2.3.0-rc.1] (2026-12-27)

The first release candidate of the Interface for 2.3. It has the features of
2.3.0-beta.2 and less code: what nothing called any more is out. The API number is 2, as
in 2.3.0-beta.2.

The program needs an industry that is built with this version: 2.3.0-rc.1 of industry.

It is a candidate, for a test host. More tests follow before 2.3.0.

**Tried on 27 December 2026** inside a build of industry 2.3.0-rc.1 made before the
release, on a throwaway virtual machine: the program started with industry after an
upgrade from industry 2.2.3, and again after a way back and a second upgrade. It
answered.

One person signed in with GitHub through the new pages. They wrote in the chat and had
an answer, from a stand-in for the model, and it was there again after a reload. They
added a line to the logbook of a ticket, and it stood on GitHub once, in their name.
They opened Obeya's room and the page that signs its frame in, and signed out. The chat
then asked to sign in.

**Not tried yet with this version:** Hold, Start and the buttons beside them on a
ticket, Auto release and any change made from Obeya's room, and the published package of
industry.

If you take it:

- On a host there is nothing to do. The program comes with industry's own release, and
  only that pair fits together.
- Whoever builds with the crates finds what changed in them below.

What does not work yet:

- With an industry of another API number, or that was built with another version of the
  Interface, the program stops at its start, with exit code 78.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When industry answers slowly, an entry of an annex can be missing from the menu.

- **The crates.** Names that neither the program nor industry called are gone, and
  nothing that a page or a call answers changes. `tehas-interface-inside`:
  `PressAnswer::content_type`. `tehas-interface-server`: the module `modules` with its
  `plain`; `h_asset` answers for those names. `tehas-interface-views`:
  `annex_view::annex_of`, `annex_view::serves_version` and
  `view_lists::Kept::say_unvouched`. `tehas-interface-program`: the module `unix`; its
  `UiConnector` is the one of `tehas-interface-inside`. New in `tehas-interface-server`
  are `tag_of` and `names_tag`, which make the entity tag of a page and compare it.

## [2.3.0-beta.2] (2026-12-27)

The second beta of the Interface for 2.3, with every feature that is planned for it.
The page of a factory shows what waits for a person. The API number is 2, as in
2.3.0-beta.1.

The program needs an industry that is built with this version: 2.3.0-beta.3 of industry.

Industry's 2.3.0-beta.3 starts the program, and it answers people there. It is for a
test host.

**Not tried yet with this version:** a real industry, and people signed in. The new
section was shown against the made-up industry of the tests alone, in Chrome where the
page is concerned. On 27 December 2026 a build of industry's 2.3.0-beta.2 ran on a
throwaway virtual machine with the program of 2.3.0-beta.1, not with this one: that
program answered with the page to sign in at the people's address, and nobody signed in.

If you take it:

- On a host there is nothing to do. The program comes with industry's own release, and
  only that pair fits together.
- Whoever builds with the crates finds what changed in them below.

What does not work yet:

- With an industry of another API number, or that was built with another version of the
  Interface, the program stops at its start, with exit code 78.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When industry answers slowly, an entry of an annex can be missing from the menu.

- **What an industry has to answer.** The calls of 2.3.0-beta.1, with this one more.

  | Call | Path | What is new |
  | --- | --- | --- |
  | 34 | `GET /v1/f/{f}/held` | what the factory holds for a person: `held`, a list of `issue`, `why`, `text`, `clear` and an optional `cut`, with `age` and an optional `more`; or `held` as null and `said`, a sentence. An industry without the call is no fault: the page has no such section then |

- **The crates.** `tehas-interface-inside`: `held` of the client is new. `tehas-interface-pages`:
  the three files `factory-holds.js`, `factory-holds.model.js` and
  `factory-holds.render.js`, and `Handler::FactoryHeld`, are new.
- **The page of a factory shows what waits for a person.** A factory can hold an issue
  until a person does something about it. The factory's page then has the section "What
  this factory holds", with a row for each such thing: the issue, the reason, and what a
  person does about it, in a sentence. It is there for the factory's allowed labellers
  alone, and only while something waits or the list was not read, which it says. For a
  factory without a chat it is there too, and says that this is shown for a factory with
  a chat. It needs an industry that has the list.

## [2.3.0-beta.1] (2026-12-26)

The first beta of the Interface for 2.3. Every press names whom its page was drawn for,
industry alone says which factories there are to press on, and no browser or cache keeps
an answer of the sign-in. The API number is 2, as in 2.3.0-alpha.12.

The program needs an industry that is built with this version: 2.3.0-beta.1 of industry
or a later one of 2.3.

This version is not for people yet. Industry's 2.3.0-beta.1 has the program with it and
does not start it: its workshop answers people itself. Do not set up the program's
socket on a host.

**Shown on a real industry,** on throwaway virtual machines, with a build of industry that
starts the program, and with nobody signed in:

- An industry was taken from its workshop to the program and back, and from the program
  back to 2.2.3 and up again. Visitors were refused for a short time at each change, and
  then the pages answered again.
- What a visitor gets who is not signed in was compared with what the workshop gives:
  the same but for headers and for how a call of the sign-in is refused.
- The program runs as a user of its own and in a network of its own.
- A hold that was set before going back to 2.2.3 was named on the way, and was there once
  after coming up again.

**Not tried yet:** people signed in, a page open in a browser, a running factory, the
chat, a press, and the view of an annex.

If you take it:

- On a host there is nothing to do. The program comes with industry's own release, and
  only that pair fits together.
- Whoever sends presses to the program by a script of their own names the person in
  `x-industry-login`; "A press names whose page it is from" below says how.
- Whoever builds with the crates finds what changed in them below.

What does not work yet:

- With an industry of another API number, or that was built with another version of the
  Interface, the program stops at its start, with exit code 78.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When industry answers slowly, an entry of an annex can be missing from the menu.

- **What an industry has to answer.** The calls of 2.3.0-alpha.12, with these changes.

  | Call | Path | What is new |
  | --- | --- | --- |
  | 3 | `GET /v1/usage` | `colours`, optional: the colour, 1 to 6, that industry keeps for each model that has one. A model without one is drawn as "other" |
  | the presses | on milestones, tickets and in the chat | come for any name that can be a factory's, also one that `hello` does not name. Industry says whether there is such a factory |

- **The crates.** `tehas-interface-model`: `is_name` and `sent_colours` are new, and what
  is sent of the token use has `colours`, which whoever builds it has to give.
  `tehas-interface-inside`: `UsageRead` has `colours`.
- **A press names whose page it is from.** The program refuses a press that does not
  say in `x-industry-login` whom its page was drawn for: 400, and nothing is done. So it
  is with a write of a framed view. Every page of the Interface names its person. Sign
  out needs no name, and neither does a read.
- Each answer of the sign-in, and of the way from one site to another that is part of
  it, tells browsers and caches not to store it (`Cache-Control: no-store`).
- In the panel of the tokens a model has the same colour after a restart of the
  program, whichever page you open first.
- **A press on any name goes to industry.** A press on a factory's milestones, on a
  ticket or in the chat goes to industry whatever factory its address names. Industry
  says whether there is such a factory. With an industry of this release, v2.3.0-beta.1
  or later, a press on a factory and one on a name that is none have the same answer
  while it is not known what the person may do: the 503 `unsure`, and nothing is
  done. The program itself says a 404 only of a name that
  no factory can have.
- **`tehas_interface_model::is_name`** says whether a word can be a factory's name. The
  program asks it before a press, and the client before each call that names a
  factory.

## [2.3.0-alpha.12] (2026-12-25)

The program knows the people's proxy by its address and its word, a chat is for people
who are signed in, and a page that cannot be opened yet asks again by itself. The
program needs an industry that answers the calls named below. The API number is 2, as
in 2.3.0-alpha.11.

This version is not for people yet. Do not set up the program's socket on a
host.

What it does not do yet:

- No released industry answers these calls. With an industry of another API number,
  or that was built with another version of the Interface, the program stops at its
  start, with exit code 78.
- No released industry installs or starts the program by itself. Until one does,
  whoever tries it out starts it by hand, and the proxy in front has to send the calls
  of annexes and senders to industry.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When industry answers slowly, an entry of an annex can be missing from the menu.

The industry that installs and starts it is built with this version or a later one of
2.3, and 2.3.0-beta.1 of the Interface follows.

Shown against the made-up industry of the tests alone, in Chrome where a page is
concerned. Not shown yet on a real industry, nor started by systemd on a host.

- **What an industry has to answer.** The calls of 2.3.0-alpha.11, with these changes.

  | Call | Path | What is new |
  | --- | --- | --- |
  | 1 | `GET /v1/hello` | `proxy`, optional, in place of `proxies`: the people's proxy, `{"address","word"}`. The word is hexadecimal digits |
  | 14 to 17 | `GET /v1/f/{f}/lines`, `events`, `queue`, `waits` | the program asks them for somebody who is signed in alone, also where the repository is public |
  | 27 | `GET /v1/people/reads/{f}` | where asking again does not help, a refusal: 403 `forbidden` or 503 `unavailable`, each with the sentence the person is shown, or 503 `no-way-to-tell` |
  | 4, 10 to 18, 20 to 24 | the reads of one factory and the presses | the same three refusals, where they are of the person and not of what was asked for |

- **The crates.** `tehas-interface-model`: the `hello` has `proxy`, a `Proxied`, in place
  of `proxies`; `Proxy`, `Word` and `SOMEBODY` are new. `tehas-interface-inside`: a `Call`
  has a `share`, `Share`, and `reads_said` gives a `ReadsSaid`, which is new. So are
  `READ_CONNECTIONS`, `OTHER_PERSON_HEADER`, `CALLER_HEADER` and `CALLER_WORD`.
  `tehas-interface-auth`: `Who::person` takes the `Person`; `Person::counted_as`, `same`
  and a `Rule`'s `within` are new. `tehas-interface-pages`: `checking` is new.
  `tehas-interface-program`: `CALLS_AT_ONCE` and `RELAYED_AT_ONCE` are new.

- The page of a factory's chat, and the way to it from the landing site, open for
  somebody signed in by their own right to read the repository, also where the
  repository is public. Who has none reads there what the chat's own data says, and
  goes on to read the factory's other pages as anybody does.
- A page whose updates end since its reader may not read the factory says that it can
  be loaded again to ask once more.
- When 160 files of views are under way for one network address, 272 more wait for up
  to 30 seconds, so 72 people behind one address can open a view at one moment.
- While your rights are still being checked, a page that cannot be opened yet loads
  itself again, four times at the most and only while you look at it. After that, or
  when you stop it, it says that it has stopped.
- A page that you leave open is loaded anew by itself once somebody else is signed in
  in the same browser: when you come back to it, when it reads something, and when you
  click into the view of an annex on it. Words that were not sent are gone then.
- What such a page asked for is answered with a sentence of its own: "You are signed in
  as person-2 now, and this page was drawn for somebody else. Load the page again to go
  on as person-2." A press says that nothing was posted.
- A page that was open during the upgrade may be loaded once more by itself.
- The page of a ticket on a factory's own site adds by itself what its bar was still
  missing, as the pages of the other sites do.
- A program that sends a message to an address that is for people alone is told:
  "This address takes no messages from programs. Who runs this industry can say which
  one does. Nothing was done." The answer is a 404 with any key and with none.
- The chat and a ticket page link an annex's view, and the link opens it on a page of
  its own. Whoever sees the view on the landing page can open it there.
- The chat of a factory, with its queue and the questions that wait, is for people who
  are signed in and may read the factory's repository, also where that repository is
  public. The factory's page, its milestones, releases and token use, and its ticket
  pages show a public repository without a sign-in.
- The panel of the tokens says how many lines of the records did not read, and
  `/usage.json` has the number as `unreadable`.
- Somebody who is not signed in is told no name of a person by the pages of a factory
  with a public repository. The token use says how much of it was local work, as one sum,
  and a release that waits for its pull request is shown without who pressed it. A
  Milestones page with nothing to show says so to everybody, and why to who is signed in.
- Only the landing page may frame the files of an annex's view. A factory's dashboard
  that was changed to frame a view stops doing so: let it link to the view's page on
  the landing site, `/v/<annex>/<view>`, with `?factory=<factory>` after it when the
  view opens as a page of its own. The files may send no form and set no base address,
  and their policy names the view's own address beside `'self'`, as industry says it.
- Live pages have places of their own for people who are signed in: 192, 24 for one
  person, and the last 48 of them for people who have none open. Visitors who are not
  signed in have 64 others, so they never take one of those.
- The live page of a visitor connects anew by itself about every 15 minutes, so that
  the visitors' places go round. The page stays as it is; where all places are taken by
  then, it says so and keeps trying.
- Each share of a person is counted by their account at the code host.
- The program knows the people's proxy by its address and by its word, which `hello`
  gives as `proxy` in place of `proxies`. The proxy names a visitor's address in
  `x-industry-caller` with the word beside it, in `x-industry-caller-word`, and a
  visitor's share of the limits is counted by that. `X-Forwarded-For` is not read, and
  is not passed on to industry. Both headers are taken off every request.
- Whoever connects without the word counts by the address of the connection. Without a
  proxy in `hello` all visitors count together. The log says so at the start, also
  when what `hello` has there is no address with a word. It also says when requests
  come past the proxy from another address, and when a request from the program's own
  machine has the header for the word though `hello` names another address for the proxy.
- A site answers under every name the proxy serves it by, also under another suffix
  than its own, and a sign-in that is begun under one, or a page that needs one, goes
  on at once on the site's own name. Past the proxy a site answers by its own name
  alone. Of the other names whose first label is a site's, the log says 16 in an hour.
- The body of a press has ten seconds to arrive whole, and that of a press on a ticket
  30.
- Where a page cannot be opened because your rights could not be checked, it says
  what to do: try again while they are still being checked, or ask whoever runs this
  industry when it stays so. Where the code host refuses you the question, or the
  workshop does not reach it for the factory, the page says that instead.

## [2.3.0-alpha.11] (2026-12-25)

The program has the whole of its pages now: the chat, the tickets, and what one
presses on them. Its limits are there, and a page asks for its live updates again by
itself. It needs an industry that answers the calls named below, and its API number
is 2.

This version is not for people yet. Do not set up the program's socket on a
host.

What it does not do yet:

- No released industry answers these calls. With an industry of another API number,
  or that was built with another version of the Interface, the program stops at its
  start, with exit code 78.
- No industry installs or starts the program by itself. Until one does, whoever
  tries it out starts it by hand, and the proxy in front has to send the calls of
  annexes and senders to industry.
- Words in a reply to the planner, or as the reason for a hold, are gone when the page
  is loaded again before they are sent.
- When you sign in to another account, a page that was open is loaded anew without
  asking, and words of the account before that were not sent are gone.
- When industry answers slowly, an entry of an annex can be missing from the menu.

The next alpha, 2.3.0-alpha.12, is the one an industry installs and starts by itself,
and 2.3.0-beta.1 follows.

Shown against the made-up industry of the tests alone: signing in and out, a press by
a person, the live updates of the chat and of a ticket, and two accounts one after the
other in one browser. Not shown yet on a real industry, nor started by systemd on a
host.

- **What an industry has to answer.** The calls of 2.3.0-alpha.10, and these. The API
  number of both is 2.

  | Call | Path | What is new |
  | --- | --- | --- |
  | 1 | `GET /v1/hello` | `proxies`, optional: the addresses that the people's proxy connects from. Without it the limits do not tell one visitor from another |
  | 2 to 6, 8 | `GET /v1/status`, `usage`, `live`, `known`, `activity`, `line` | each is answered for the person of the call, or for nobody. Call 7, the achievements, is gone |
  | 9 | `GET /v1/factories` | the factories with a chat that the person may read; 202 while more may come |
  | 14 | `GET /v1/f/{f}/lines?after=` | the chat's lines; a line may have `"state": "not-answered"` |
  | 15 to 17 | `GET /v1/f/{f}/events`, `queue`, `waits` | the chat's stream, its queue, and what waits for a person |
  | 21 | `POST /v1/f/{f}/say` | `key`, optional: a text that comes again with its key is posted once |
  | 22 | `POST /v1/f/{f}/waits` | `question`, optional: a row that asks another question is a 409 |
  | 23, 24 | `POST /v1/f/{f}/queue`, `control` | a move in the queue, and taking control |
  | 26 | `POST /v1/people/exchange` | `account`, optional: the person's account at the code host |
  | 27 | `GET /v1/people/reads/{f}` | `none`, for a factory without a repository |
  | 30 | `GET /v1/annexes` | answered for the person of the call, or for nobody |

  The 200 of 2, 3, 4, 5, 6, 8, 9 and 30 has the header `x-industry-seen`: `whole` or
  `waiting`, and 16 hexadecimal digits. The stream of 4 has an event `seen` too. Where
  it cannot be found out who may read a factory the answer is a 503 of the kind
  `unsure`.

- **The crates.** The API number is `API_VERSION` in `tehas-interface-program` and
  `status::API` in `tehas-interface-model`. `tehas-interface-inside`: `ACCOUNT_HEADER` and
  `annexes_at_once` are new, `known_at_once` is gone, and `status`, `usage`, `known`,
  `activity`, `line`, `factories` and `annexes` give a `Seen` beside their answer.
  In the model `Seen`, `SeenData` and `SEEN_EVENT` are new, the status has
  `hold`, and its pools have `running`. `tehas-interface-pages`: `Shell` has `account`,
  `seen` and `waiting`, and `busy` is new. `tehas-interface-auth`: `Person` has an
  account, `places` and `SIGN_INS_MAX` are new, and `end_login` takes the time.

- A message of a program in the chat that a restart of the workshop left without
  an answer says so below its words, and to look in the chat before it is sent
  again (tehas-app/tehas-industry#3367).
- When the code host takes a sign-in back, the person's earlier sign-ins end by their
  account there, where both sign-ins name it, and not by their login. So one from
  before the login changed ends too, and whoever had that login before stays signed
  in.
- A sign-in that runs out at the code host ends alone. The same person's
  sign-ins in other browsers go on, each to its own end. When the code host
  takes a sign-in back more than five minutes before its end, or names no end,
  the person's earlier sign-ins still end with it.
- The pages of the chat, a ticket, the landing and a factory follow their streams in
  one way (tehas-app/tehas-interface#108). While the server does not answer, or
  after the connection broke, a page asks again by itself, after 2 s at first and
  30 s at the most, each page a little apart from the others. A tab that nobody
  looks at asks every five minutes after its first tries, and at once when it is
  shown.
- Meanwhile a line on the page says that it is not up to date, and why. The line
  goes when the page is up to date again.
- When the person is signed out, may not read the page or there is no such page,
  the line says that, and the page asks for its stream no more. A ticket that was
  shown stays on the page, with what was typed in it.
- The program serves the chat's page and all it reads
  (tehas-app/tehas-interface#108): `/`, `/chat` and `/chat/<factory>` on the
  chat's site, the factories, the lines, the queue, what waits for a person, and
  the stream of a factory's chat. What is one factory's follows its repository:
  the chat's data of a public factory answers without a sign-in. Its page wants
  one: a visitor's box is closed, and the way to the sign-in is shown, which
  leads back to the line a link named.
- An event over 8 MiB, on the stream of the chat or of a ticket, is told as one
  named `failed` with the mark `last`, and there the stream ends.
- The chat's page says when it hears that the chat cannot be read, and why, under
  what it shows, and when an answer takes long. While the server gives no answer
  it goes on asking, for the factories at the start and for an open chat. After a
  refusal it stops, and says to copy a message that was begun. It says too when a
  part of the chat is too large to be shown.
- The program uses `proxies` of `hello`: a visitor's address is the last entry of
  `X-Forwarded-For`, on a connection from one of those addresses alone. It is
  what a visitor's share of the limits is counted by. Without it all visitors
  count together, and the log says so at the start.
- At most 1536 connections of people are served at once, and fewer where the
  program may open few files, which its log then says. The next ones wait. A
  connection that sends no whole request in 10 seconds is closed, and an idle
  one after 150.
- A `hello` over 8 MiB is not read, and the program does not start.
- A passed-on call's 5xx goes on whole, with its words. Only where there is no
  answer does the program say that industry is not answering.
- At most 32 sign-ins begin and 64 come back at once, and one network address
  cannot take them all. One too many meets a page that says so, with
  `Retry-After`, and a reload goes on with the same sign-in. The program waits 45
  seconds for the exchange of a sign-in, and 5 for its start.
- A sign-in has one session on each site, and a login at most 16 sign-ins at
  once: one more ends the one used longest ago.
- Industry hears of four ended sign-ins at once, and up to 1024 wait for it. A
  line of the log that a visitor can bring about is written once a minute, and
  then the number of the others.
- At most 64 calls are passed on to industry at once, and one network address
  cannot take them all. The answer has 45 seconds to begin. A late one is a 504, and
  one that says nothing for 60 seconds is broken off.
- At most 64 pages are drawn at once for visitors who are not signed in, and 128
  for the signed in. The next ones wait up to 2 seconds in a line. Whoever finds
  no place meets a page that says so. So many visitors do not hold up the people
  who work.
- At most 256 live streams are open, 24 for one login and 64 for all visitors. A
  stream that opened without numbers reads them again after 5 seconds.
- The page of a view says that industry is not answering when the read of the
  views had no answer.
- A view's site names the landing site and the sites of the factories its annex is
  on for as those that may frame it, and no other factory.
- The page of a view asks about its own factory by itself, so it is there also
  when industry is slow to answer for others.
- The files of views have 864 places of their own, 160 for one network address.
- A passed-on call whose connection breaks before the answer is answered 502.
- A person has 32 reads and 4 writes of framed views under way at once, 2 of the
  writes with a body over 64 KiB, and everybody together 256, 64 and 16. One write
  too many is refused before its body is read, and the page says that nothing was
  done. A view may ask again for a read or a stream that found no place.
- A person has 4 presses on the program's own pages under way at once, and everybody
  together 256. One too many is refused before its body is read, and the page says
  that nothing was done.
- The events of a ticket's page and those of a chat count among the 24 live streams of
  a login. A page that finds no place for its stream says so and asks again by itself.
- Two answers with the lines of a chat are on their way to a login at once, four to all
  visitors, one of them to one network address, and eight to everybody.
- A live stream whose next line is too long tells the landing page and a factory's
  page so, and they do not ask for it again and again.
- The page says that a view gets no more updates also when one of its events was too
  large for it.
- The body of a press and of a framed view's call may rest for
  30 seconds and take ten minutes in all, so a slow line can send it. After that it
  is a 400 that closes the connection, and nothing was done. The page of a press
  waits 160 seconds in all, the sending included. Then it says that it is not known
  whether the press was done.
- The page of a framed view waits 62 seconds for a call, and 674 for one with a
  body, past all the program may take for it.
- The limit on connections holds on the listener handed over by systemd. The next
  ones wait in its queue, also from one start of the program's service to the next.
- A stop takes 8 seconds at the most, whatever is still open. The log says how many
  sign-outs industry was not told of.
- In a factory's row on the landing page, "Obeya" opens Obeya's room for that
  factory in the program's own pages. The link is there where the room opens for
  the person.
- When the chat or a ticket's site takes over a sign-in from the landing site,
  another sign-in that the browser still held there ends, on every site.
- What you write in the chat's box and have not sent is there again when you load the
  page again in the same browser tab, for each factory, up to 4000 characters. A
  message whose answer did not come is posted once when you press it again. What is
  kept is yours alone: another person's page takes it away, and a page with nobody
  signed in does not show it. The logbook's box of a ticket keeps its text in the
  same way.
- When you go back to a page, or open a closed tab again, the page is loaded anew.
  Words you had not sent in a reply to the planner or as the reason for a hold are gone
  then.
- A page that was open before you signed in to another account posts nothing for the
  new one: it says "You are signed in to another account now, so nothing was posted.
  Load the page again to go on." Every read of a page names the person it was
  drawn for. Once you look at such a page, or it reads something, it is loaded anew by
  itself, and words that were not sent are gone.
- When your sign-in has ended the chat stops and says "Sign in again to go on.", with
  a link that opens it again. It says to copy your message only where the browser tab
  could not keep it.
- What a person presses in the chat works in the program
  (tehas-app/tehas-interface#108): a message, a choice on what waits, a move in
  the queue, and taking control. Each goes to industry
  once, for the person who is signed in and from the window it was pressed in.
- After a press the chat's page says what is known of it. When nothing was done it
  says so and why; when somebody else has control, it names them. When the answer
  was lost it says that it is not known, and where to look first.
- A message stays in the box until the chat has taken it, and what was written
  meanwhile stays too. Each message goes with a key. After a lost answer the
  words left in the box go with the same key, and are posted once. They are a new
  message when they were changed or written again, and when the chat has shown
  them.
- A choice names the question that the page showed, and each press of one is a
  message of its own. It goes to the chat it was pressed in, also when another one
  is open by then.
- Where only a new page helps, the page says so, and to copy first what is begun
  in the box.
- While the chat cannot be read, and for a visitor, nothing can be pressed: the
  message, the choices and the queue say why. What is in the box stays.
- The chat says above its box while more factories may still come that industry is
  finding out which you may read, and says it no more once all are known. While
  there is none yet it asks soon six times and then every 30 seconds.
- Once you have touched the chat's message box, by its focus or by words, the page
  opens no other tab by itself. The one that the address named is marked when it
  comes, and opens by a press.
- What you write in the chat's box stays with its factory: it is not in the box of
  another one that you open, and is there again when you come back. While no
  chat is open the box is closed.
- A page that says that something may be missing looks again by itself also where
  its bar has no value for what its person may read. It stops, and says so, once
  the sign-in has ended.
- The page of a factory that has no repository is shown to the people on that
  factory's own list.

## [2.3.0-alpha.10] (2026-12-24)

The program now has its first limits, the views of the annexes work on its
pages, and the menu has the entries the annexes name in their own lists. The
people's address is for people alone: the calls of annexes and senders are
refused there. It needs an industry that answers the calls named below.

This version is not for people yet. Do not set up the program's socket on a
host.

What it does not do yet:

- The chat's page and what one presses there answer that they are not served yet.
- The page of a factory without a repository is not there (404). It comes
  with 2.3.0-alpha.11, for the people on that factory's own list.
- No released industry answers call 33, by which a framed view's calls go on. With
  such an industry a view hears `down` for each of its calls.
- When industry answers slowly, an entry of the menu can be missing, or one whose
  address has `{factory}` can lead to another factory, and the page does not say so.
- The limits are the first ones: on reads, on lengths and on `Host`. More come with
  the next alpha.
- No industry installs or starts the program by itself. Until one does, whoever
  tries it out starts it by hand, and the proxy in front has to send the calls of
  annexes and senders to industry.

The next alphas: 2.3.0-alpha.11 is to have the whole program, 2.3.0-alpha.12 is the
one an industry installs and starts by itself, and 2.3.0-beta.1 follows.

Shown against the made-up industry of the tests alone: signing in and out, a press by
a person, the calls of a framed view, and the menu with the annexes' lists. Not shown
yet on a real industry, nor started by systemd on a host.

- **What an industry has to answer.** The calls of 2.3.0-alpha.9, and two things more.

  | Call | Path | What is new |
  | --- | --- | --- |
  | 30 | `GET /v1/annexes` | two fields for each annex: `menu`, the views it puts in the menu, and `page`, its page for people. An industry that sends neither gets no such entries and no such links |
  | 33 | `/v1/relay/{annex}/{path}` | one call of a framed view, for the person who is signed in |

- **The public names.** `api/public-names.txt` lists the public names the program
  answers itself: `/health`, `/auth/frame`, the page of an annex's view, and the relay
  of a framed view with its three headers.
- The program has limits of its own.
  - At most 128 reads go out over `ui.sock` at once. One more waits up to 2
    seconds for a place, and then counts as not answered. A press, a passed-on
    call and the calls of a sign-in never wait for one.
  - Up to 32 connections stay open for the next reads, and an idle one is
    closed within a minute. A passed-on call has a connection of its own.
  - A read's answer has at most 64 MiB, and one event of a stream 8 MiB, its
    id and its name included. A stream with a longer one ends.
  - A request with no `Host`, with two, or with one that is no name and port is
    answered 400. `/health` answers all the same.
  - The program does not start when `hello` names one host for two sites, a host
    with an empty part, or a web host that is no name. A page shows at most 40
    characters of the code host's label.
  - tehas-interface-inside: `Inside::known_at_once` and `is_host` are new.
- The people's address is for people. The calls of annexes, under `/annex/`, and of
  senders, `/api/<factory>/messages` and what is under it, are answered 404 there.
  On the landing, chat and host sites the answer says that the proxy in front has
  to send them to industry itself. The body is not read and industry is not asked.
- What is under `/host/` is passed on for a factory's own site alone, only a `GET`,
  and with no body.
- tehas-interface-inside: `is_signed_out`, `PublicRequest::body` and
  `PublicRequest::bytes_body` are gone.
- The program takes the people's listener from systemd, as the socket called
  `people`, and opens none by itself. A connection that comes before industry has
  answered waits and is answered after. Without that one socket the program ends
  with 78 and says why. Where `hello` names another address than the socket's, it
  serves nothing, says both and tries again.
- In tehas-interface-program `Listener` and `PEOPLE_SOCKET` are new, and `run_with`
  and `run_with_copies` take where the listener comes from.
- The program relays the calls of a framed annex view, at `/relay/<annex>/` on the
  landing site (tehas-app/tehas-interface#141). It asks who is signed in and
  whether the view opens for that person and that factory, and hands the call to
  industry, which sends it to the annex. The view gets the annex's answer, or one
  word: refused, down, reload or failed.
- An open stream of a view ends when the person signs out.
- When a view's stream is lost and the view does not open it again within five
  seconds, the page says that the view gets no more updates and may be out of date.
- When no answer comes to a view's write, or none that can be passed on, the page
  says that it is not known whether it was done, until the page is loaded again.
- In tehas-interface-inside `Inside::relay` is new, call 33.
- The menu has the views the annexes name in their own lists
  (tehas-app/tehas-interface#116).
  - They stand among the program's own items by their number, and none before
    Industry: one with a lower number comes right after it, a plugin's view too.
    Each entry of an annex, such a view as well, has the annex's name under its
    title.
  - An entry called Industry, Chat, Sign in, Sign out or Releases, or as a
    factory, is left out, whatever its case, its spaces and its characters that
    are not seen. An annex may use its own name. A letter that only looks the same
    passes, and the name under it says whose it is.
  - A list puts at most eight entries in the menu, the first by their numbers. A
    title longer than 24 characters is cut and ends in "…", and a run of white
    space in it is one space.
  - An annex's own title for a factory's Releases is drawn only where the annex is
    on for that factory.
  - One entry at the most is marked as the page one is on, the program's own first.
  - A plugin's view in the bar has a place of 160 by 40 pixels, also while it loads
    and where it does not, so the bar keeps its height.
  - tehas-interface-pages: `MenuEntry` has a new field, `annex`.
- What the program answers by itself, as `/health` and the refusal of a host it
  does not have, says `no-cache` and `nosniff` as its other answers do.
- The numbers of a factory that is not there are refused with a problem in JSON.
- The sign-in's page marks Chat in its menu for the chat of a factory too.
- The pages of a factory that has no repository say that there is nothing there.
- The landing page links the page an annex has for people beside each factory the
  annex is on for and the person may read. Industry has to say which annex has
  such a page and where it is.
- A person whose login has an underscore can sign in. GitHub gives a managed user
  of an enterprise such a login, `<handle>_<shortcode>`
  (tehas-app/tehas-industry#3374).
- The files copied from industry are compared with industry v2.2.1, the last
  release they are copied from (tehas-app/tehas-interface#139). What it changed
  in them came with the earlier 2.3 alphas; `sync.toml` now names it, and no page
  changes. The table of the pages' routes is held against that release too.
- The vendored files of tehas are recorded as those of its v2.2.1. They are the
  same bytes.
- A view site answers the senders' messages and what is under `/host/` with its
  own 404, as it answers every other address that is no file of a view
  (tehas-app/tehas-interface#133), and nothing of the request is passed on to
  industry.

## [2.3.0-alpha.9] (2026-12-24)

A person can act from the program's own pages: on a ticket, on all three sites
that show it, and on a factory's milestones. Each press goes to industry once,
also when the browser sends it twice, and a page says when it is not known
whether a press was done. The program's whole run is a function of its library,
so that industry can build the program from this tag. It needs an industry that
answers the calls named below.

This version is not for people yet. Do not set up the program's socket on a
host.

The ticket and milestones pages were shown against the made-up industry of the
tests. Not shown yet on a real industry: signing in and out, a press by a person,
a ticket page's live events, and the program started by systemd. The chat's page
still answers that it is not served yet.

- **What an industry has to answer.** The calls of 2.3.0-alpha.8, and the six by
  which a person's presses go to industry. Each brings the person, and the
  window where one is named.

  | Call | Path | What the program sends |
  | --- | --- | --- |
  | 18 | `POST /v1/f/{f}/milestones` | a release and a patch with `version`, the one the page showed |
  | 20 | `POST /v1/f/{f}/ticket/{n}/act` | an answer and a reply with `question`, where the view named one; a text for the logbook with `key` |
  | 21 | `POST /v1/f/{f}/say` | a message, with `key` |
  | 22 | `POST /v1/f/{f}/waits` | a press on what waits |
  | 23 | `POST /v1/f/{f}/queue` | a move in the queue |
  | 24 | `POST /v1/f/{f}/control` | taking control |

  This version of the program asks 18 and 20. The other four are in the client
  and are not asked yet. An industry that takes these presses has to accept
  `version`, `question` and `key`.
- The client has the calls by which a signed-in person's presses go to industry,
  18 and 20 to 24 (tehas-app/tehas-interface#106): a press on the milestones, an
  act on a ticket, a word in the chat, a wait pressed, a move in the queue, and
  control taken. Each goes out once and is never tried again, and has 150
  seconds. Its error says whether industry refused the
  press, whether the press never reached it, or whether it is not known if it was
  done. No error shows what was sent.
- A word in the chat can carry a key, 200 bytes at the most, by which industry
  can tell a second press of the same text from a new one.
- On the reads for a page's script, 9 to 17, any 5xx that is a problem with a
  title is now an `Error::Problem` with its sentence, as a 503 was already. It
  was an `Error::Quiet`.
- What the crates offer changes with it.
  - tehas-interface-inside, new: `Inside::press_milestone`,
    `Inside::act_on_ticket`, `Inside::say`, `Inside::press_wait`,
    `Inside::move_queue` and `Inside::take_control`; `PressError` and
    `PressAnswer`; the limits `PRESS_BODY_MAX` and `ACT_BODY_MAX`; and `CALLS`,
    the list of every call the client can make, each an `Endpoint` with its
    number, method and path.
  - tehas-interface-fake-industry, new: `FakeIndustry::record_presses`,
    `FakeIndustry::arrived`, `FakeIndustry::messages`, `Answer::cut_off`,
    `Answer::begun`, `Answer::locked` and `SAY_KEY`.
- The program answers by the route table on the chat's site and on each
  factory's host site too, not on the landing site alone
  (tehas-app/tehas-interface#108). A page that the program does not serve yet
  still answers 501. For who is signed in, what is no route of a site is now 404
  there, and so is a path under `/auth` that the sign-in does not have. A
  visitor gets the sign-in or the 401, as before.
- On the landing site `/chat` and `/chat/<factory>` lead to the same path of the
  chat's site, and `/signin` is there for who is signed in.
- What the crates offer changes with it.
  - tehas-interface-model: `TicketLinks::base`, the address of a factory's
    tickets that a number ends, is new.
  - tehas-interface-pages: `Handler::TicketSay` and its three routes are gone,
    as the ticket's chat is. In the table of routes a factory's queue follows
    its repository, and a move in it needs a sign-in, as the program does
    already.
- On the ticket page "Reply to the planner" opens a form for the words of the
  reply, up to 4,000 characters (tehas-app/tehas-interface#108). An empty or too
  long reply is told there and not sent.
- The words stay in the form until the reply is taken: after a refusal, when it
  is not known whether it was done, and when the page draws itself anew. When
  another question waits by then, the page says so, and sends the words only once
  the person has said that they are for it. When the question changes again under
  that warning, the page says that too, and the next press only takes note of it.
- When the ticket takes no reply just now, the form says why.
- tehas-interface-pages: `ticket_parts::REPLY_MAX`, the longest reply, is new.
- A sign-in that another website starts waits for a press: a link from there to
  `/auth/signin` shows the sign-in page, and its button begins the sign-in and
  keeps the way back. A link on the industry's own sites, a typed address and a
  bookmark begin it at once, as before, and so does a browser that does not say
  where it comes from, as over plain http.
- The program serves a factory's milestones and releases, the pages and their
  data (tehas-app/tehas-interface#108). They follow the factory's repository,
  and only the factory's dashboard may frame the releases.
- On the milestones page a release and a patch name the version that the page
  showed, in a new field `version` of the press, so that industry can refuse one
  that is no longer that version. The page shows why and draws itself anew.
- When a press on the milestones page has no answer of its own, or a 5xx but for
  a 503 that says why, the page says that it is not known whether it was done,
  and to look at the milestones before pressing again. The sentence stays until
  the next press, beside the release that waits, if one does.
- A page or data that is still being made when the person signs out is not
  handed over. The browser gets what somebody who is not signed in gets there:
  the sign-in page, the way to it, or a 401 for data. The same holds when the
  browser signs in anew meanwhile, and for a live stream that has not begun. A
  press that is under way is answered as before.
- A press on a factory's milestones page works in the program
  (tehas-app/tehas-interface#108): a release, a patch, an epic moved, a milestone
  dropped. It goes to industry once, in the name of the person who is signed in,
  with what the page wrote. Industry says who may do it, and its answer is the
  page's.
- Every press of a signed-in person is to go by the one function that this one
  goes by. It takes a press only from a page of the same site, as JSON and up to
  its size, and only while the person's session lives. For who is not signed in a
  press is a 401 on every address, and no longer the sign-in's page on one.
- One press is one call, also when the browser sends it again by itself, as it may
  when the connection ends before the answer. The page gives each press an id, in
  the header `x-industry-press`. A press that comes a second time makes no call
  and gets the answer of the first. The program keeps an id for five minutes after
  its answer. After a restart of the program a press of a page from before it is
  not taken: the page says that it is not known whether it was done, and to look
  before pressing again.
- What a page hears of a press is what is known of it. When industry was not
  reached, it is that nothing was done. When the answer was lost or does not
  read, it is that this is not known, and to look before pressing again.
- On the milestones page nothing can be pressed while a press is under way, also
  when the page reads its data again meanwhile. The read that follows a press has
  30 seconds, and whatever comes of it the buttons can be pressed again. A press
  that has no answer after 160 seconds is told as not known.
- What the crates offer changes with it. In tehas-interface-inside
  `PressAnswer::shown` is new: the answer for the page's script, if its words are
  fit to show. `PressAnswer::title` and `PressAnswer::holder` leave out what is
  not, as a sentence that is too long or has a control character, and give
  `&str`. `PRESS_HEADER` is new, and the calls of the public routes take that
  header out.
- A press on a ticket's page works in the program, on the landing site, the
  chat's site and a factory's host site (tehas-app/tehas-interface#108): an answer
  to a question, a reply, the other actions, and a text for the logbook. It goes
  to industry once, in the name of the person who is signed in, with what the
  page wrote, the question it showed and the text's key among it. Industry says
  who may do it, and its answer is the page's.
- When the answer to a press on the ticket page says itself that it is not known
  whether it was done, the page does not say so a second time. When the answer
  says that the press is done, or the comment posted, the page adds no doubt.
- After a restart the program finds industry sooner. In its first minute it tries
  again 1.5 seconds after a try ended, and later after 30 seconds, as before. In
  that minute the log has one line for each new reason.
- The log says that a start went well only once the people's port is bound.
- The program ends at once when it is stopped while it waits for industry.
- In tehas-interface-program `run` is new: the whole program, for a `main` that
  does nothing else.
- The program serves the ticket page on the landing site, the chat's site and a
  factory's host site, with its data and its live events
  (tehas-app/tehas-interface#108).
- On the ticket page an answer to a question, and a reply, name the question that
  the page showed, in a new field `question` of the press. When the ticket has
  changed in the meantime, the page says so and draws itself anew.
- When a press on the ticket page has no answer of its own, or a 5xx but for a
  501 or a 503 that says why, the page says that it is not known whether it was
  done, and to look at the ticket before pressing again. On the milestones page
  a 501 that says why is told as it is too.
- tehas-interface-model: `ISSUE_MAX`, the largest number of a ticket, and
  `issue_number`, which reads one from an address, are new.

## [2.3.0-alpha.8] (2026-12-23)

The Interface's own program signs people in through its industry, and an annex
in its frame too. It shows a factory's pages to whoever may read that factory's
repository, draws the page of a view that an annex opens as a page, and says how
old its numbers are and what failed since. Every press names the person its page
was drawn for. It needs an industry that answers the calls named below, and the
crates' interface changes.

- The client has the calls that sign a person in and out, 25 to 29
  (tehas-app/tehas-interface#106): the provider's address, the person for a
  code, whether somebody may read a factory's repository, the sign-out, and
  the code for an annex's page. The program gets a login and a random handle,
  never the person's token. Each call goes out once and has a time limit, and
  no error or log line shows what was sent.
- A person signs in to the program through industry
  (tehas-app/tehas-interface#112): it asks industry for the provider's address
  and hands it the code, and keeps a login and industry's random handle, never
  a token. When industry refuses or does not answer, a page says so in a
  sentence, with a link to begin again.
- A session ends 24 hours after its sign-in at the latest, and earlier when the
  sign-in ends at the provider or after 12 hours without a request on any of
  the sites. A restart of the program ends every session. An open live stream
  ends with its session, and so does a hand-off to another site that is still
  under way.
- A sign-out ends the session of the browser's cookie, and every session on the
  other sites that comes from the same sign-in, whatever industry answers. When
  a browser that has a session on a site signs in there again, the old session
  ends in the same way.
- When industry answers that the provider no longer takes a person's sign-in,
  the session it was asked about ends, with that person's older ones in all
  their browsers. One they signed in to later stays until the same is said of
  it or of a later one, and for 24 hours after its sign-in at the most.
- The program tells industry once of each handle that has no session left. It
  does not tell it again when industry does not answer, and a restart tells it
  nothing.
- On https the session cookie has the `__Host-` prefix on every site. A sign-in
  under way is held by the browser, and is good for one way back. Two tabs that
  sign in at once share its cookie, and the last answer to reach the browser
  says what is in it: one of the two may have to begin again.
- A sign-in that is refused leaves one line in the program's log, with the step
  it came to or the status industry answered. No code, state, handle, login or
  address is in it.
- The program does not start when the origins industry names do not agree with
  one another, or are http under a suffix of more than one label.
- What the crates offer changes with it.
  - tehas-interface-auth, gone: `Failed`, `Person::token`, `Auth::names`,
    `Auth::pending`, `host_names`, `host_site_cookie` and
    `clear_host_site_cookie`.
  - tehas-interface-auth, changed: `Person::new` takes the login, industry's
    handle and the end of the sign-in at the provider. `Auth::start` asks for
    no link and answers a `Start`. `session_of` takes the site too. `Exchange`
    has an async `link`, whose state is a `Secret`, and a new `sign_out`, which
    answers a `Told`. `Given` has a new field, `log`. `SignIn::gate` and
    `SignIn::person` are called on an `Arc`. `Auth::end_login` takes the
    `Person` a call was made for. The session's cookie lasts `SESSION_MAX`, not
    `IDLE`.
  - tehas-interface-auth, new: `SESSION_MAX`, `Person::handle`,
    `Auth::dropped`, `Auth::sweep`, `SignIn::end_login`, `SignIn::sweep`,
    `cookie_names`, `Start`, `Told`, `Log` and the module `names`;
    `SignIn::session` and `SignIn::alive` are public.
  - tehas-interface-inside: `Inside::sign_in_link` takes the code host's web
    host, `SignedIn` has `ends_at`, and `PersonHandle::expose` is public.
  - tehas-interface-model: `Exchanged` has `ends_at`.
  - tehas-interface-pages: `signin_failed` is new.
  - tehas-interface-program: `Refusing` and `refusing` are gone, and `Industry`
    and `through_industry` stand in their place. `call_for` is new. `Mount` has
    no `obeya`, and its `exchange` is made from the `hello` of each start.
- In the program a factory's pages follow its repository, as in industry 2.2
  (tehas-app/tehas-interface#142). Anyone may read the page of a public
  repository's factory, its token numbers and its live stream, signed in or not.
  Of a private one only who may read the repository gets them: another signed-in
  person reads that their account cannot, and who is not signed in is asked to
  sign in, as on every other page. When it cannot be found out, no page answers,
  also for a factory whose repository industry does not know just now.
  A ticket's data and events, and every press, still want a sign-in.
- The shell's bar names a signed-in person only the factories they may read, and
  the page of an annex's view answers for any other as for a factory that does
  not exist.
- The program asks industry each time and keeps no answer. An open live stream
  of a factory ends within seconds once industry no longer says yes. When
  industry answers slowly or not at all it ends within 30 seconds, or within 65
  when that happens while the stream begins.
- In tehas-interface-inside a read ends after ten seconds without its whole
  answer, as an industry that is not answering. A stream has that limit until it
  begins. The public family has none.
- A read of the annexes that fails is in the program's log by its kind, once per
  change and at most every ten minutes.
- An answer that the provider no longer takes a person's sign-in counts only
  while a session of that sign-in is still open. A sign-out in one browser no
  longer ends that person's older session in another when such an answer is under
  way. In tehas-interface-auth `Auth::end_login_in` is new, and
  `SignIn::end_login` ends nothing for a person with no session left.
- A press names the person its page was drawn for
  (tehas-app/tehas-interface#149). When somebody else has signed in to the same
  browser since, in another tab, the press does nothing: the page says who is
  signed in now and keeps what was typed. It holds for the chat, the ticket page
  and its logbook box, the milestones, and an annex's view framed in a page. A
  page that was open during the update works as before.
- The program's pages say how old the token use is and what failed since, as
  industry's own page does (tehas-app/tehas-interface#151): that the gate gives
  no answer any more, that the token use or millwright's activity was not read
  yet, and that the activity did not read the last time, with the rows of the
  last good read under it. Industry is no longer named for a failure that is not
  its own.
- When a call behind a page fails, neither the page nor its stream nor the log
  line about it has the error's own text, only a sentence by its kind. It could
  hold a value of the answer, or the path of the socket. A program that cannot
  start still logs why.
- Numbers of which industry does not say how old they are are drawn with no age,
  and not as read just now.
- With a gate that works the pages have the graph of the tokens of each second
  and their mean from the first drawing on, and it stays when the panel is
  swapped. An open live stream reads the other numbers again every 15 seconds,
  also while the seconds come.
- In the internal API the calls 3 and 6 can say when the last try failed and of
  what kind it was, never its text, and 3 can have the last line of the seconds
  in `live_line`. An industry that sends none of this is drawn as before. In
  tehas-interface-model the module `reading`, `usage::Sent` and
  `usage::sent_line` are new, and in tehas-interface-inside `usage` and
  `activity` answer a `Reading`, so `UsageRead` has lost `age` and has `live`.
- An annex signs a person in inside its frame through the program
  (tehas-app/tehas-interface#112): `/auth/frame` asks industry for the one-use
  code and posts it to the origin it was asked with, and to no other. Industry
  says whose origin that is, and its refusal is shown as it says it, but for one
  that holds the origin or the challenge. Whoever is not signed in signs in first
  and comes back to the same page. The origin and the challenge each have to be
  there once and whole.
- The program passes `/annex/<name>/` on to industry for every annex, not for
  Obeya alone, and from the landing site alone, where industry answers it. A
  name of another shape is a path nobody knows.
- The Room page speaks of any annex, not of Obeya alone.
- What the crates offer changes with it.
  - tehas-interface-auth, gone: `Seat`, `Served`, `challenge`,
    `SignIn::take_frame`, `Given::obeya`, and of `Auth` `frame_code`,
    `frame_take`, `frame_person`, `frame_alive` and `frame_end`. Industry keeps
    the codes and sessions of frames.
  - tehas-interface-auth, new: `Exchange::frame`, which every `Exchange` has to
    have, and its answer, `Framed`.
- `hello` can name the addresses the people's proxy connects from, as
  `proxies` (tehas-interface-model: `Hello` has the new field). It is
  optional, and read and kept, not used yet.
- The table of the pages' routes says what industry 2.2 says about who may see
  a page (tehas-app/tehas-interface#139). A page or file of one factory follows
  its repository, a new word in the table: anyone may read it while the
  repository is public, but for a ticket's data and events, which ask for a
  sign-in, and its readers alone while it is private. The releases follow it
  too and are no longer open to all. Every press of a person still needs a
  sign-in. The page of one annex view, `/v/<part>/<view>`, is in the table.
  This changes what the crates offer: `Audience::FollowsRepository` in
  tehas-interface-routes and `Handler::ViewPage` in tehas-interface-pages.
- Two refusals of a sign-in no longer name GitHub or leave the subject open, as
  in industry 2.2: "the sign-in's answer holds no code" and "the sign-in's
  answer of who signed in has no login".
- The program draws the page of a view that an annex's plugin opens as a page,
  `/v/<annex>/<view>`, as industry 2.2 does (tehas-app/tehas-interface#139).
  It asks for a sign-in and nobody may frame it. It may frame the files of
  that plugin and of the views its bar frames, no others. The bar no longer
  frames such a view: it links to its page, once for each factory the annex is
  on for. For that the internal API's list of annexes (endpoint 30) says which
  factories those are, in a field that must be there (`factories` of
  tehas-interface-model's `Annex`). An answer without it does not read, and then
  no view is shown.
- No file of an annex's view over 16 MiB is read or served, and a view list
  that leaves out many views, or others each time, is reported in a few lines
  at most every ten minutes, both as in industry 2.2.
- A site of tehas-interface-server can be told whose factory it is
  (`Site::of_factory`), so that it serves the table of a factory's own ticket
  site, whose paths name no factory. `build` of tehas-interface-routes refuses
  a route that follows its repository on anything but `GET`, and its error is
  now `BadCore`; such a route of a view is left out, with
  `Reason::FollowsNotGet`. The views crate's `PluginView` has a new field,
  `page`, and the crate has `LARGEST` and `serves_version`.

## [2.3.0-alpha.7] (2026-12-23)

Two parts leave the pages, as 2.3 drops them: the achievements panel and the
ticket's chat with the assistant. The ticket page has a box for its logbook
instead, which keeps its text until it is surely posted. The Interface's own
program follows what its industry says about its sites, its code host and its
factories. It needs an industry that sends the new fields of `hello`, and the
crates' interface changes; both stand below.

- The Interface's own program follows more of its industry
  (tehas-app/tehas-interface#106). It names the code host industry is built
  for, and links tickets there alone, in place of a fixed GitHub
  (tehas-app/tehas-interface#137). On each factory's own site it passes
  `/host/` on and answers nothing else, and an annex's view may be framed by
  the landing page and the factories' dashboards, no longer by the ticket
  sites (tehas-app/tehas-interface#140). The menu and the chat links name the
  factories that have a chat, the menu has Releases for a factory with
  milestones, whose page links them, and the token panel says how old its
  numbers are.
- Ticket links and framing go by the whole origin of the site they name, port
  and scheme with it; sign-in, its redirects and its cookies go by the
  landing site's. A `signed-out` in industry's own spelling,
  `urn:tehas:industry:signed-out`, ends the sessions of its login. An industry
  of another release stops the program with 78 and names both versions,
  whatever the rest of its `hello` looks like.
- What the crates offer changes with it.
  - tehas-interface-model: `Hello` gains `milestones` and `adapter`, of the
    new type `Adapter`; `Origin` gains `origin`; `OriginSite` gains `Factory`.
    `Hello::limits` and the type `Limits` are gone.
  - tehas-interface-inside: `Inside` has calls 9 to 17, two of them streams
    (`Events`, and `Start` for where the chat's begins). `Call` has two new
    public fields, `person` (a `PersonHandle`) and `window`, so a literal of
    it no longer compiles without them. `usage` answers a `UsageRead`, the
    document with its age. `Error::SignedOut` is no longer a unit variant: it
    and `Error::Problem` have the refusal's `body`. On calls 9 to 17 a 503
    with a JSON object as its body is an `Error::Problem`, not
    `Error::Quiet`. `is_signed_out` is the one rule for that refusal.
- The logbook's box keeps its text until the ticket page has its own answer
  that the comment is posted (tehas-app/tehas-interface#146). When a sign-in
  ends while a text is in the box, the page stands and says so, and the tab
  keeps the text, also when the page is loaded again, until it is posted or
  emptied or another person opens the ticket there. When the answer is lost,
  or is not the page's own, the page says that the comment may be on the
  ticket already. The box now sends `{"kind":"log","text":"...","key":"..."}`:
  one key for one text, so that the industry can post it once. A further press
  of the same text sends the same key, until the box is emptied, another text
  is posted, or two later ones are pressed. A reason typed for Hold stays while
  something is added to the logbook.
- After the update, load the open ticket pages again: in a tab that was open
  since before it, the box to write in no longer works.
- The achievements panel is gone from the landing page and from a factory's
  page, as 2.3 drops it (tehas-app/tehas-industry#3128). A factory's
  `usage.json` answers its `panel` alone, and the page's poll reads past an
  `achievements` key that an older industry still sends. This changes what the
  crates offer: tehas-interface-model has no `achievements` module,
  tehas-interface-pages has no `achievements_panel`, `pages::Landing` has no
  `achievements` field and `pages::factory` no such argument, and
  tehas-interface-inside does not ask endpoint 7, whose number stays unused.
  The token fields of the usage model stay as they are.
- The chat with the assistant is gone from the ticket page, with its attached
  files, as 2.3 drops it (tehas-app/tehas-industry#3129). The pane it was in is
  named Activity and keeps the presses, the ticket's history, the question's
  answers and the quick actions. The logbook has a box in its place: "Add to
  logbook" posts what is written there as a comment on the ticket, as the
  person. It sends a press of the kind `log` to the ticket's `act` route, with
  no `row`, which an older industry refuses. Kept rows of the old chat
  are not drawn. This changes what the crates offer:
  `tehas_interface_pages::ticket_parts` has no `ACCEPT`, `FILE_MAX`,
  `FILES_MAX`, `FILES_TOTAL`, `size` or `SHAPED_NO_LOG`, and has a `LOG_MAX`.

## [2.3.0-alpha.6] (2026-12-22)

The pages take the last changes industry 2.2 made to them: the adapter named
by its label, the shell that frames an annex's view and relays its calls,
and the Milestones page's reason for a refusal. The program starts, and the
internal API has its client.

- **The internal API has its client: `crates/inside`, with `crates/fake-industry`**
  (N2a, tehas-app/tehas-interface#105): the calls to industry's
  `ui.sock` for endpoints 1 to 8, 30 and 32 — `hello`, the public
  documents, the reads the pages are drawn from, the annexes and the
  byte-for-byte public family — each answering a model of
  `tehas-interface-model`, with the headers of 2.3 (the request id made
  when absent, the two program-owned headers stripped on the public
  family) and the errors of 2.6: problems pass, `signed-out` is its own
  answer, and everything that says industry is not there is quiet, which
  draws the page plain. The fake is an HTTP/1.1 server on a Unix socket
  with recorded answers, the peer check of `ui.sock` on accept, and the
  three ways of std5 R6: answering, silent, oddly. `tehas-interface-model`
  gains `annexes`: names, origins, served, pins (the `Registry`'s and the
  `Vouched`'s asks). Everything here is a building step behind the one
  pair `ui-program` and sits behind `unstable-routes` until it ships
  (docs/plans/2026-12-15-interface-program.md, 2 and 5.1).
- **The program starts: `crates/program`** (N1, tehas-app/tehas-interface#104):
  the `industry-interface` binary. It reads `hello` on `ui.sock` and holds
  the versions to its own — a mismatch is a broken install and exits 78 —
  binds the people's listener `hello` names, answers `/health` with the
  word `ok` while `hello` answers, lets a request's `Host` pick its site
  (a known site answers 501 until its pages land with N3 and N5, an
  unknown one 404), and stops cleanly on a signal. No settings and no
  secrets of its own (docs/plans/2026-12-15-interface-program.md, 4.1).
- **The five building features leave the record, unshipped** (N0,
  tehas-app/tehas-interface#103): `ui-router`, `ui-files`, `ui-views`,
  `ui-signin` and `ui-door` with their specs, and the registries go empty
  with them. Their work comes back as building steps behind the one pair
  `ui-program` (docs/plans/2026-12-15-interface-program.md, 5.1). The flag
  machinery stays: the record is empty, the tests hold, and the next
  feature this repository takes writes a spec again.
- **The pages name the adapter by the label industry hands in**, as
  industry 2.2's own pages do: the body's `data-adapter` that the scripts
  read, the sign-in button, the queue's, the milestones' and the ticket
  page's words. Industry names it once with
  `pages::set_adapter(label, web_host)`, beside `set_version`, from its
  shipped entry; until it does, the pages say "the adapter". A ticket's
  links out are checked by `ticket_parts::item_url` on that web host, by
  the rule of the ports' item page reader, in place of `github_url` on
  github.com (`item_url_on` takes the host as an argument).
- **The shell frames an annex's view and relays its calls**, as industry's
  workshop does from v2.1.1 (Obeya's room, tehas-app/tehas-industry#2586
  and tehas-app/tehas-industry#2587). `PluginFrame` gains `annex` and
  `view`; the bar tells each framed `<tehas-plugin-view>` its annex
  (`data-annex`), its view, the theme (`VIEW_THEME`) and the locale
  (`VIEW_LOCALE`), and loads `shell-relay.wire.js`
  (`assets::SHELL_RELAY_WIRE_JS`), which sends a view's calls to the
  landing site's `/relay/<annex>/` route as the person. `pages::view_page`
  draws a view an annex opens as a page, one frame the size of the page,
  with the theme's new `plugin-page` rules. The program's bar fills the
  two new fields from the view it frames. The relay, `view.html` and the
  relay's Node test are new files that the recorded industry commit does
  not hold yet.
- **The Milestones page says a refusal's title as its reason**, as
  industry's does from v2.1.1 (tehas-app/tehas-industry#2952): a read that
  comes back as a refusal in the one problem shape carries its reason in
  `title`, and a person whose sign-in ended saw an empty page. The page now
  says the title, the older `error` text when there is none, and the
  status when it has neither. Its new Node test loads the page against a
  stand-in server.

## [2.3.0-alpha.5] (2026-12-15)

The release that tehas-industry takes its pages from. No page, script or
style changed since alpha.4.

- **The checks of the pages run here.** Industry checked the pages' files in
  its own gate, and stops when it deletes its copy of them. Those checks are
  in this repository's gate now: every test page is run by a test, the page
  scripts' reading of JSON and drawing of Markdown is held to its place, names
  that industry retired do not come back, and the rest of what its gate asked
  of these files. The property tests run at their larger numbers in every
  run of the gate. What did not come needs a crate or a document of
  industry's, and the count of public modules, which the API freeze at beta.1
  replaces. (#22)
- `alerts::kind_word` of tehas-interface-pages is public: industry names an
  alert in its chat with the words of the banner. (#22)

## [2.3.0-alpha.4] (2026-12-15)

This alpha adds what the Interface needs to serve tehas-industry's pages
itself: a route table, a server, the view lists and the sign-in. Industry
does not use any of it yet, so nothing changes for anyone who runs it.

The new code is unstable. Its four new crates and the page table are behind
the cargo feature `unstable-routes`, off by default, and may change in any
release.

Some words below: an annex is a part that is added to an industry, such as
Obeya, and its plant is the program that runs it.

- **Feature flags.** `.tehas/features.toml` records five features, all still
  being built and off: ui-router, ui-files, ui-views, ui-signin and ui-door.
  Industry settles the values and hands them in with `Shell::handing`. The
  page's top bar then carries them, with the APIs industry serves, and a
  page's script can read them with `flags.pure.js`. With nothing handed in,
  every page is as it was.
- **The route table**, tehas-interface-routes. The core and each annex
  register their routes, and one function makes one ordered table of them.
  No annex can take a path of the core or of another annex. What was left
  out is reported, with the reason.
- **The server**, tehas-interface-server. A router checks who may ask each
  route and calls its handler.
  - Its forwarding door is new. It passes a signed-in person's request to an
    annex's plant, signed and with a short list of headers, and passes back
    only JSON and event streams. The door writes the type and the cache rule
    of each answer itself. An open stream ends with the person's session, the
    route or the plant.
  - It also serves the files the pages load, with the answers industry gives:
    the same types, cache rules, entity tags and gzip. Only names on a fixed
    list are served. Two files are not industry's, the scripts of the feature
    flags.
- **The page table**, `routes` of tehas-interface-pages. It lists industry's
  page routes for the landing site, the chat site and a factory's host site,
  with who may ask each. Its doc names the routes that are left out. A test
  compares it with industry's source and recorded answers.
- **The view lists**, tehas-interface-views, copied from industry: what each
  annex wants shown in the menus and pages, and the site that serves an
  annex's views. The rules and limits are industry's.
- **The sign-in**, tehas-interface-auth, copied from industry: the sessions
  and cookies, the codes that pass a session between the sites, and the
  answers under `/auth`. Who can sign in is as before. It holds no code of
  GitHub's: industry hands in the exchange with the provider.

## [2.3.0-alpha.3] (2026-12-15)

The first alpha built on the 2.2 work. 2.3 alphas are tagged on branch
v2.3 and may be broken while GitHub leaves the cores.

The page models arrive in a crate of their own, tehas-interface-model: the
parts of `industry status --json` the pages draw, and what the landing page
needs beside it. The landing page and its panels (the pools, the disk, the
endpoints, the features, the liveness, the alert banners and the line) are
drawn in tehas-interface-pages from them, with the markup industry draws.

The millwright's activity and the achievements are drawn here too, from
models industry fills from its own state, with the markup industry draws. So
is the address of a ticket the two panels link to, TicketLinks.

The token panel follows: its models, read from the gate's `usage --json` and
`live --json`, and its drawing, with the markup industry draws.

The record now names a commit of tehas-industry's v22_riphub, df6bec32, in
place of the tag v2.1.0-beta.6. No file copied before differs between them.

## [2.3.0-alpha.2] (2026-12-15)

The Interface is on the 2.3 line from this release. v2.2.0 became the
release that takes GitHub out of tehas-factory and tehas-industry, and
the work planned for 2.2, the Interface with it, moved to 2.3.

The first sync of the record: every copied file now follows
tehas-industry v2.1.0-beta.6 (was v2.1.0-beta.2). The pages' tests gain
the four property suites over a vendored fast-check and pure-rand, the
chat models' tests carry the upstream security fixes' coverage, and the
record's 179 files and 4 constants are held to the new tag by
cargo xtask sync check. Two notes: the ticket wizard's arms went with
the files the drop deleted upstream (owner decisions 90 through 93),
and prototype/index.html is kept one line off the tag's bytes — the
stray brace the wizard drop left there is filed as
tehas-app/tehas-industry#2780 and returns to verbatim at the first tag
carrying the fix.

## [2.3.0-alpha.1] (2026-12-14)

Tagged first as v2.2.0-alpha.1 and tagged again as v2.3.0-alpha.1 on the
same commit, where the workspace version still reads 2.2.0-alpha.1. It
has a tag and no GitHub release. The text below is as it was written,
when the line was 2.2.

The first release of the Interface, the UI layer leaving
tehas-industry on the 2.2 line. An alpha: no compatibility promise, no
upgrade path, and nothing installs it yet — the Industry pins these
crates by tag from its 2.2 window and serves them from its own web
server, and the first such pin lands after this tag.

Window A landed the mechanical copy from tehas-industry
v2.1.0-beta.2 (the vendored tehas front from tehas-factory
v2.1.0-beta.4), byte for byte where the plan names it verbatim; every
copied file is held to its original by the record in `sync.toml` and
`cargo xtask sync check`. The crates are `tehas-interface-a2ui`,
`tehas-interface-site`, `tehas-interface-pages` and the repository's
xtask; their tests — the node model tests, the islands' ratchet, the
browser pages, the ticket parts — run under `scripts/verify.sh`, which
CI also runs on every pull request. The release workflow re-runs it
strict, where no step may skip, and publishes this section as the
release body.

The repository follows tehas-standard std5 and keeps jigs
(`.tehas/jigs/`). Two named absences: the ticket wizard is not here —
it is dropped, owner decisions 90 through 93, with industry's own drop
in tehas-app/tehas-industry#2745 — and the pages' property suite and
vendored fixtures arrive with the first B-window sync of industry's
newest v2.1 tag.
