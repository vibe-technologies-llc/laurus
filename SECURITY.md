# Security

Laurus reads scenes, assets, scripts and network traffic that may come from anyone, so a flaw in
how it reads them is a security bug: a crash, a hang, an allocation out of proportion to the
input, a path that leaves the folder it was given, a script that escapes its budget, or a packet
that does more than the protocol allows.

## Reporting

Report it privately, through the repository's private reporting form (*Security*, then *Report a
vulnerability*), and not in a public issue. Say what input does it, what it does, and the commit
you built. A file that shows it can be attached to the report.

You will hear back within a week. The fix is made in private and published with an advisory once
it has landed, crediting you unless you would rather not be named.

## Supported versions

Laurus has no release yet. Fixes land on `master`, and only `master` is supported.
