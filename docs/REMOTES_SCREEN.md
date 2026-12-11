# The remotes screen

One screen, the same in the setup app (`app/desktop`) and the phone app (`app/gpui-ios`): the
remotes a Hub knows, each drawn as its kind of remote. A key pressed on a real remote lights up on
its drawing, and the remote glows, so you can see that the Hub hears it. A remote picked up by
mistake can be unchecked, which unpairs it. A PS3 Blu-ray remote can be paired from here.

Both apps build on `app/remotes` (crate `hng-remotes`): the list, the drawings, the key events,
the requests and every sentence. Each app has its own network code and draws with its own GPUI.

## Where it opens

- The start screen: "See a Hub's remotes".
- The end of the install: "Check your remotes".
- Then the Hub (an address), then a sign-in when the Hub's sign-in is on (an admin account: the
  remote list is admin-only), then the screen.

## What it reads

| What | From |
|---|---|
| RF remotes (Harmony) | `GET /api/rf/status`: the `slots` with `active: true` |
| The Bluetooth LE remote | `GET /api/bt-status`: `target` / `remote` |
| The PS3 remote | `GET /api/bt-status`: `bd_remote` (only on Hubs with `fix/bd-remote-input`) |
| Changes and key presses | `ws://<hub>:8089/ws` (`?token=` when sign-in is on): `snapshot`, `rf_status`, `bt_status`, `button` |

The WebSocket's first frame, `snapshot`, holds both status objects, so the screen needs no REST
call to start. `Remotes::apply` takes every frame; `Remotes::who_pressed` names the remote of a
`button` event:

- An RF key carries its `slot`.
- The Bluetooth LE remote and the PS3 remote both send `source: "bt_remote"` and no address. A
  name the Bluetooth LE remote never sends (`design::BLUETOOTH_NAMES`) is the PS3 remote's; so is
  any key while the PS3 remote's link is up (it connects for its presses); else the LE remote's.
- `source: "api"` (the web UI, MQTT) is no remote: nothing lights.

## Lighting

`Lights` keeps the time; each app passes its clock in milliseconds and redraws while
`Lights::active` is true.

- A key lights on its press and goes dark on its release, after 180 ms at least. With no release
  (an RF release can be lost, a held key sends nothing more) it goes dark after 1.5 s.
- The remote glows on each press and fades over 1.6 s; its name reads "Heard" meanwhile.
- A key its drawing has no place for is named in words under the remote ("Pressed: Live").

## The drawings

`design::Family` per kind of remote (`Remote::family`, from the RF `model`):
Touchscreen (Ultimate, Ultimate One, Elite, 950, Touch, Pro), Companion, Smart Control,
Bluetooth (Google TV style), PS3, Generic. Each `Design` is in units of its own width (100):
the body (`width`, `height`, `radius`), an optional touchscreen, decor (the D-pad ring, rocker
pills, a panel) and keys (`names` the Hub reports, `label`, `rect`, `round`, `tone`). Every shape
is a rounded rectangle. The tests check that each key is on its body, that none overlap, and that
the drawings carry the names in `rf_keymap.c`, `bt_remote.c` and `bt_bdr.c`.

These are drawings of each kind of remote's shape and layout, made for Harmony-NG; no product
picture is used.

## Unchecking and pairing

- Unchecking asks first (`text::unpair_question`, or `text::UNPAIR_SHORT` on the remote's own card, as the setup app does), then `api::unpair`: `POST /api/rf/unpair
  {"slot": N}` (always with the slot: without one every RF remote is unpaired),
  `POST /api/remote-unpair`, or `POST /api/bt-bd-remote {"action": "forget"}`. Checking it again
  cannot undo that: the remote is paired again as usual.
- The PS3 card, shown when the Hub knows the PS3 remote (`Remotes::ps3_supported`) and has none:
  hold START and ENTER, press Pair (`api::pair_ps3`), and the Hub looks for about 10 s
  (`ps3_pairing`). The remote appears through `bt_status` when found. A `404` means the Hub's
  build has no PS3 remote.

Unpairing and pairing need an admin session; with the Hub's sign-in off, none.

## Keeping the apps in step

Changes to the crate or this file land on `app/remotes-shared` first; both apps merge it in the
same round, and the session that changed it tells the other.
