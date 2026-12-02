# Security policy

## Supported versions

RRails hasn't had a release yet. Fixes go to `main`.

## Reporting a vulnerability

Please don't open a public issue. Report it privately through GitHub instead:
[open a security advisory](https://github.com/sethhorsley/rrails/security/advisories/new).

Include what an attacker could do, how to reproduce it (a small app made with
`rrails new` is ideal), and the commit you tested. You should hear back within
a week. Once a fix is on `main`, the advisory is published with credit to you,
unless you'd rather stay anonymous.

Areas where a bug is most likely to matter: CSRF protection, session and cookie
encryption, credentials, SQL building in `Relation`, and HTML escaping in views.
