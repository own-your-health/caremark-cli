# Changelog

## Unreleased

v0.1.0 will be the first release. Breaking against `main` before it:

- `--patient` takes a person's id from `patients list`, or the label
  `patients label` gave them, and never a first name. A name typed on the
  command line stays in shell history and in any agent's transcript, and
  the label stands in for it (medical-common DESIGN §1). Give each person a
  label once, then pass it. The exit 2 for a word that was one person's
  label and another's first name is gone with the fallback.
- Giving a label held by a person the latest family read did not list is
  exit 2, as for anyone else's label, and no longer moves it. The remedy
  is the `patients label --patient <LABEL> --clear` that frees it.

- **Every command that reads the site or uses its sign-in names its profile
  with `--profile`.** `CAREMARK_PROFILE` is no longer read. Without the flag it
  is exit 2, listing the configured profiles, before the keychain is read or a
  request made.
- `profiles add` and `profiles remove` print `profile-change/v1` (`action`,
  `name`), not `profile-add/v1` and `profile-remove/v1`. Adding a configured
  profile is exit 2 (was 0 with `added: false`), and removing one that is not
  is exit 2 (was 4).
- A keychain that refuses the read, or whose dialog nobody answers,
  is exit 3 (was 1), and one out of reach is exit 5 (was 1). A denied dialog
  stays exit 1. `error.reason` is `key_not_read`, or `keychain_unreachable` for
  the last. What is stored is kept, so a script checks for `key_not_read` before
  it takes exit 3 for a lost sign-in.

Also:

- `profiles rename <FROM> <TO>`: the profile stays signed in, with its labels
  and browser profile. `profiles leftovers` lists the sessions and browser
  profiles that no profile in the config has; `--remove <STORAGE_NAME>` deletes
  one after asking. A profile added from now on keeps what it has under a
  storage name of its own, so one removed and added again starts signed out.
- `auth login` reads the vault's key before the window opens or stdin is read,
  and stores nothing for a profile that was removed meanwhile.
- `auth logout` leaves the browser profile in place when the session could not
  be deleted. `profiles remove` starts with the browser profile, and removes
  nothing while Chrome is open on it or the keychain is out of reach.
- A cookie the site changes is written back under a lock, and not for a profile
  that was removed meanwhile. A read that ends during `auth reset` cannot put
  its session back.
- `auth reset` says that it covers every `--config` and that caremark.com is
  not told.
- Two caremark commands that change the config at once both land.
- Pins cli-common v0.56.0 and medical-common v0.6.17. Building needs Rust 1.89.
- The repository moved to own-your-health/caremark-cli, and medical-common
  and medrec-cli with it. `self-update` reads releases there, the
  medical-common pin and `cargo install --git` name the new owner. The
  FHIR tag system and the keychain service keep their names, so records
  and sign-ins already stored still match. GitHub redirects the old URLs.
- A `--json` error carries `remedy` (and `reason`, where it has one)
  apart from the message (cli-common v0.33.4), so a script reads the next
  step without parsing the text.
