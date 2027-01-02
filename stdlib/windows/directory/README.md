# Active Directory contacts on Win64

A native RustV application can list eligible users in one domain, read a
subset of their contact attributes and update existing values in a reviewed
profile. The [example](example.rv) counts users in a specified container.
It never requests their contact attributes. The separate [authentication
client](../../service_clients/README.md#directory-authentication) verifies
a supplied password and performs a single profile lookup.

## Build and check

Use a source checkout, GNU Make, a backend with the
`x86_64-pc-windows-gnu` target and MinGW-w64. Cross-build on a supported
Unix host. The library uses the Windows system libraries `Wldap32`, `Userenv` and `Kernel32`.

```sh
make check-winldap-host
make compiler-winldap
make check-winldap
```

The seed compiler builds [the directory rules](rules.rv) in pure RustV.
They handle controller names, distinguished names, filter escaping, GUIDs,
UTF-16 length limits, decimal values and account eligibility.
[Card rules](card_rules.rv) handle vCard text and line framing.
[Policy evaluation](policy_rules.rv) checks domain boundaries, link flags
and extension identifiers against the same offline tests on both targets.
The native adapter handles sessions, searches, changes and platform data.
The last command needs Wine. Set `WINLDAP_RUNNER` for another launcher.
The host and target suites use an in-memory directory. They do not search
or modify a real domain. On native Windows, run
`winldap-tests.exe --ignored --exact winldap::tests::native_session_options`
to exercise the system option and page control APIs before connecting.

Link your translated native RustV program with the same target and backend.
Use `--extern rustv_winldap=build/windows/librustv_winldap.rlib`. The
[build rules](../../../mk/winldap.mk) show the complete example. Set
`WINLDAP_NATIVE`, `WINLDAP_BACKEND` or `WINLDAP_LINKER` to override the
native source translator, backend or cross-linker. This library is a source SDK component.
Run `make check-windows-examples` to link the [label preview](../../../examples/windows/contact_labels.rv)
with the separate [Windows application library](../README.md). That example
uses only synthetic, in-memory vCards.

## Select a controller and read a profile

Call `Directory::open(controller, base, group)` on a blocking worker using
a trusted controller's full DNS name. Use a dedicated account with only the
permissions needed in the selected organizational unit. The [WinLDAP
adapter](winldap.rv) opens LDAPS on port 636 with Windows certificate
validation. It checks for TLS 1.2 or 1.3 before sign-in.
[Negotiate](https://learn.microsoft.com/en-us/windows/win32/api/winldap/nf-winldap-ldap_bind_sw)
uses the current Windows identity and the system's authentication policy.
There is no password parameter, certificate override or cleartext fallback.
Keep the controller under local administrative control. A remote request
must never choose a host to which the process authenticates.

An empty search base selects the controller's default domain. For a smaller
scope, use the exact distinguished name of a container in that domain.
An optional group DN limits results to direct members of that group.
The client checks the controller's DNS name, AD capabilities and
synchronization state. It disables automatic reconnect and referrals and
uses the domain scope control on subtree reads. Drop the directory after
the operation. Do not pass its session between threads.

* `containers(cancelled)` lists up to 10,000 child organizational units and
  containers named Users. Each result contains a `name` and the complete
  `dn`. Use the exact DN with the original controller and group to open a
  narrower scope. Enumerating containers requests no user attributes.
* `users(cancelled)` reads identity attributes in pages of 500. It excludes
  disabled, expired, machine and trust accounts. The callback runs before
  each page. If paging is unavailable on the first request, both scans
  discard that result and start a separate search under the same base and
  domain scope. It must succeed with fewer than 500 results. Cancellation,
  later page failures, duplicate identities or incomplete results return
  an error. A user scan reads at most 100,000 entries
  and 1,000 pages. Missing results are never instructions to delete users.
* For an interactive review, use `review_users(cancelled)`,
  `review_profiles(ids, fields)` or `review_affiliations(ids, include_policy)`.
  Each returns an `AccountReview`. Only `entries` contains eligible results.
  `unverified` lists GUIDs and account names with an `AccountIssue` for a
  missing or invalid `userAccountControl` or `accountExpires`. Keep these
  diagnostics private. Never use them as updates, removals or evidence of
  access. Set `include_policy` only with permission to read policy evidence.
  Resolve the reported field or its read permissions and repeat the review.
  No missing date is treated as a never-expiring account. Cancellation,
  duplicate identities, unexpected GUIDs, invalid scope and incomplete
  pages fail the entire review. Identity checks include disabled and expired
  accounts even though they appear in neither result list. Ordinary reads
  and `replace` still require valid account status. All GUID lookups reject
  a reply with a continuation cookie or more rows than requested before any
  optional policy lookup.
* To retry a missing status field during review, call
  `directory.set_status_recheck_limit(64)` before the first review. The
  default is zero. Each call sets a new budget of up to 256 extra searches
  shared across subsequent reviews. After all initial identities pass
  validation, each candidate gets at most one base-object search with the
  same session, group filter, GUID and projection. The entire new row must
  verify on its own and agree with the original identity, any known status
  and update sequence number. Recovered entries may follow other results.
  Match by GUID. A malformed status field disqualifies the row from a
  retry, even when the other status field is missing. A principal that
  cannot be decoded as a single text value prevents a retry. If it is
  unreadable only on the second reply, the account stays unverified with
  `StatusCheck::Invalid`. An absent optional principal can match an absent
  principal. Call
  `directory.status_recheck(id)` immediately after a successful review for
  the optional `StatusCheck` of that GUID. `Verified` is the only successful
  recovery. `Missing`, `Invalid`, `Denied`, `Unavailable`, `Changed` and
  `Ineligible` leave the initial issue in `unverified`. A transport error,
  unexpected identity or incomplete reply fails the review. A missing field
  alone cannot establish that access was denied.
* `Guid::parse` accepts a nonzero GUID in dashed form. Formatting the
  result returns the same identifier in lowercase. The library translates
  between this form and AD binary byte order.
* `profiles(ids, fields)` accepts 1–64 unique GUIDs and a list of distinct
  fields. The result includes identity, job details, the local update
  sequence number and only the requested contact fields. Match by ID,
  since order and membership can change. Missing, ineligible and
  out-of-scope accounts have no result. Unexpected or ambiguous values
  stop the read. `profile.value(field)` returns an optional string.
  Treat names and values as private.

* `affiliations(ids)` accepts 1–64 unique GUIDs. It returns a separate
  read-only snapshot of each eligible identity, its local update sequence,
  company, city, region, country, employee type, manager DN and sorted
  direct group DNs visible to the caller. The `memberOf` attribute does
  not describe primary or transitive membership. Never authorize a user
  with this information. The library rejects ranged responses and limits
  each group list to 1,500 values. Ordinary contact reads omit these fields.

* `policy_affiliations(ids)` adds optional `Affiliation.policy` context.
  Request it only with explicit permission. It reads descriptions of up to
  128 direct same-domain groups and up to 128 user policy links on the
  account's domain and ancestor OUs, including ancestors of the selected
  base. Linked objects must be in that domain's Policies container. Reads
  are exact base lookups with a 512-entry cache per batch. No share or
  remote computer is opened. Inspect `incomplete` for skipped or unavailable
  context. Missing descriptions and links do not prove absence.
  If constructing an `Affiliation` directly, initialize `policy` to `none()`.

A link's `state` is `linked`, `link_disabled`, `user_disabled` or `blocked`.
The library recognizes client extension categories, not individual setting
values. It respects [link flags and inheritance](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-gpol/08090b22-bc16-49f4-8e10-f27a8fb16d18)
and keeps one eligible placement where possible. It does not simulate site
links, loopback processing, security filters, WMI or item-level targeting.

On Windows, [GetAppliedGPOListW](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getappliedgpolistw)
is queried only for the selected user's valid binary SID and recognized
extensions on this computer. Matching local history sets `computer` and
the link's `applied` categories. A missing SID or unavailable history
leaves those fields empty. This reports what the machine recorded when
it processed policy. It cannot prove a particular setting won or that
the account can use a resource. The SID stays inside the read.

A controller may deny individual attributes without returning an error.
Use an identity with the necessary read permissions. `MissingBase` identifies
an absent or invalid container. `Account` indicates missing or invalid account
status. `Range`, `Referral` and `Paging` distinguish incomplete replies.
`Search(code)` contains only the numeric LDAP result for other query failures.
No error includes directory diagnostics, names or contact values.

## Keep a container and contact view

Save `directory.bookmark()` before changing the active container. A
[bookmark](location.rv) holds the selected DN and GUID and the original
scope. `restore` verifies the controller, domain, initial base, group and
object identity. A different object at the old DN fails the check. The
selection remains unchanged on failure. Use `breadcrumbs` for display.
The domain GUID is available through `domain_id` only at the domain root.
For the local Windows library, pass the optional DNS name and the domain
GUID's `to_windows_bytes()` to `domain::DomainReference::from_directory`.

Use `base_snapshot` for a [container reading](base.rv) with dates and
`base_office_snapshot` when office details are needed. Compare a fresh
`refresh_base` result with `changes_since`. A change to the update number
alone does not imply that any displayed field changed.

For an individual contact, use `find_selected(key, request)` with a
[ContactRequest](details.rv) or pass `selection.request()` from a
[ContactSelection](selection.rv). Select only the editable fields and
extra sections the view needs. Addresses, alternate phones, SMTP aliases,
language preferences, structured names, organization details and object
dates are independent choices. Reading a list never grants permission to
edit its values. `project` can narrow a local view. When refreshing with
a different selection, inspect added and removed sections separately from
changes to the fields in both readings.

## Review drafts together

1. Retain each original `ContactDetails` and create a [Draft](draft.rv)
   from its profile. `stage_all` validates a batch before installing it.
   `DraftHistory` keeps undo and redo steps. `Draft::merge` compares
   proposals against a common draft without contacting the directory.
2. Use `selection.with_pending(draft)` to retain pending fields when
   changing a view. `review_contacts` accepts 1–64 distinct prior readings
   from the same scope. Results follow their original order, including
   unavailable or unverified contacts. Neither status instructs the
   application to remove a contact or discard its draft.
3. For a complete [contact batch](contact_batch.rv), pass one matching
   draft per original row to `review_drafts`. Show `compared()` and
   `omitted()`. Require an explicit decision for every conflict and for
   every field being discarded. Supply one `DraftDecision` per GUID,
   including empty decision lists for rows without conflicts or omissions.
4. `BatchReview::resolve` previews the full set. `accept` replaces local
   drafts together only while every original draft still matches. It
   rejects duplicate, missing and unrelated GUIDs. No directory write
   occurs. `refresh_contacts` similarly replaces a complete local contact
   view only after all rows refresh successfully.

## Exchange selected fields

Use [CardExport](card.rv) for a vCard and [CardFile](card_file.rv) for
up to 128 selected cards. Version 4.0 is the default. Choose 3.0 or mixed
versions explicitly. `CardRecord::parse_mixed` can preserve structured
business details for comparison. Review candidate methods on a separately
selected draft with `review_card` and `propose`. An imported name or
email address never chooses the directory account.

For a worksheet, give [ContactSheet](sheet.rv) an explicit set of labels
and columns. `review_rows` takes the application's own row-to-contact
mapping. Missing cells, empty text, read-only fields, invalid input and
editable values have separate states. Propose only reviewed cells.
For labels, [LabelTemplate](labels.rv) tracks UTF-16 spans so a preview
can highlight the source field. Keep exported text private. The
[round-trip tests](checks_exchange.rv) use fictional contacts.

## Review a directory thumbnail

Call `directory.thumbnail(id)?` for a single eligible GUID. An absent
account returns `None`. A snapshot with `bytes() == None` means the server
returned no value. Check `user()` and `version()` alongside the original
bytes when presenting a change. Routine contact reads omit pictures.

Validate and encode the image in the application before calling
`directory.replace_thumbnail(&before, &jpeg)?` on a writable connection.
The SDK accepts 1 to 102400 opaque bytes for
[`thumbnailPhoto`](https://learn.microsoft.com/en-us/windows/win32/adschema/a-thumbnailphoto).
It rejects empty and unchanged input. There is no clear operation.

A fresh read must still match the reviewed snapshot, including the scope,
account and controller-local version. A single Modify deletes the exact
previous binary value if present and adds the replacement. An absent
value permits only an add. These value checks protect the photograph
during submission. Other attributes can still change concurrently.
Success requires a newer version and an exact read-back. On
`Error::Unconfirmed`, read again and review before retrying.

## Apply a reviewed edit

Show both values to the operator first. Limit the review lifetime in the
application. Keep the original profile until confirmation and do not
serialize a write request for later use. For example, a native RustV
application can use this function after an operator confirms one number.

```text
use rust native;
use rustv_winldap::{Directory, Error, Field, Profile};

fn set_telephone(&mut Directory directory, &Profile reviewed, text number)
    -> result<Profile, Error> {
    directory.replace(reviewed, &[(Field::Telephone, number)])
}
```

`Field` admits only telephone, mobile, fax, pager, IP phone, mail and web
page. The caller must have read each requested field. The library refuses
clears, duplicate keys, unchanged values and writes to a read-only controller.
It accepts at most 64 UTF-16 units for a phone, fax or pager, 256 for mail
and 2,048 for a web page. Apply any narrower local syntax policy first.

`replace` checks the scope and reads the same GUID again. A changed
snapshot stops the update. It submits a single [Modify
request](https://www.rfc-editor.org/rfc/rfc4511.html#section-4.6) containing
specific old-value removals and new-value additions. The comparison uses
the server's attribute matching rules. The version check precedes that
request and is not a server-side lock. The library verifies the new values
and an increased version on the same controller. There is no cross-account
transaction or automatic retry. For `Changed`, read again and ask for a new
review. For `Denied`, check delegated permissions. For `Unconfirmed`, the
server may have committed the request. Read the account before doing
anything else. `directory.reconcile(draft)` performs a fresh read against
the same baseline. `meets_readback` checks the observed values and update
number. It cannot identify the writer and never retries the modification.
