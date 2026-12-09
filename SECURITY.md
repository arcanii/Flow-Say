# Security

## Reporting a vulnerability

Please don't report a security hole in a public issue. Report it privately
through this repository's **Security** tab: **Report a vulnerability**. Only
the maintainer sees it there, and you can talk it through before anything is
made public.

Say what Flow-Say does that it shouldn't, how to make it happen, and on which
system and version (`say --flow-say-version`). The words, voice and flags
that show it help most. Leave out anything secret.

There's no bounty, and no promise of a time to answer, but every report is
read, and a fix goes into the next release on each system it touches.

The same private report takes a report under Flow-Say's [code of
conduct](CODE_OF_CONDUCT.md), with a title that starts with **Conduct:**.

## Supported versions

Only the newest release on each system (in flowapp's catalog, listed in
[Flow-releases](https://github.com/arcanii/Flow-releases)) gets fixes.
`flowapp upgrade` brings it.

## What Flow-Say guards

- **What it fetches.** Kokoro's model and voices, and UniDic for Japanese,
  are fetched the first time they're needed, from their own GitHub
  releases, over https, following redirects only to GitHub's hosts, and
  each is checked against the size and SHA-256 the program carries before
  it's put in place. UniDic's zip is unpacked through a folder of its own,
  each file's CRC-32 checked, no name in it leaving that folder.
- **What it runs.** espeak-ng is run from the download's own `libexec/`,
  and on the Mac the system's `say` from `/usr/bin/say`, by their full
  paths, never a program found on the PATH. The text is handed to
  espeak-ng on its input, never on a command line.
- **What it keeps.** `people.json` holds the names of the people it talks
  to, how each is said and their voice, beside its files, and nothing
  else. Nothing is sent anywhere.

Flow-Say's downloads are signed with Flow's own key, and `flowapp` checks
that signature before anything is put in place ([flowapp in Flow's
manual](https://github.com/arcanii/Flow-Terminal/blob/master/docs/manual/flowapp.md)).
A way past that check, or past a fetch's checks above, is the most serious
kind of report.
