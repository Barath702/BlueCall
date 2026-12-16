# Testing BlueCall

There are two kinds of tests, and they are kept strictly apart:

1. **Automated tests** that need no hardware. They were run for this release;
   the results are below.
2. **Hardware tests** with a real Android phone. They were **not** run for
   this release: the build environment had no Bluetooth adapter and no
   phone. The checklist at the end is what remains to be done.

Simulated calls exist only in tests and in development builds made with
`--features sim`. The release binary and the RPM do not contain the
simulator.

## 1. Automated tests

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
dbus-run-session -- cargo test
cargo build --release
```

The integration tests start their own simulated services on a private bus,
hence `dbus-run-session`.

### Results for 0.1.0

Run on Fedora 45 (x86_64) with Rust 1.100, GTK 4.24, PipeWire 1.6.12,
WirePlumber 0.5.19, BlueZ 5.88.

| Check | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| unit tests (`src/`) | 178 passed |
| `tests/telephony_sim.rs` | 11 passed |
| `tests/bluetooth_sim.rs` | 4 passed |
| `tests/pbap_sim.rs` | 8 passed |
| `tests/control_bus.rs` | 1 passed |
| `tests/pipewire_live.rs` (via `scripts/test-pipewire-live.sh`) | 3 passed |
| `cargo build --release` | builds |

### What they cover

- **Unit tests** – the call state machine (incoming, outgoing, waiting,
  held, ended; answer / decline / hang-up; timer start; mute and transfer
  state including time-outs; status derivation; settings and autostart
  changes), number normalisation and matching, the vCard reader (2.1 / 3.0 /
  4.0, encodings, photos, call-history fields), contact search and caller
  matching, call-history filters, the PipeWire graph rules (identifying the
  HFP nodes, routing decisions) and SPA pod encoding, controller placement
  and work-area handling, animation springs, settings loading and file
  permissions, command-line parsing, bus supervision and backoff.
- **`telephony_sim`** – the real telephony actor against a simulated
  `org.pipewire.Telephony` that implements the manager, gateway, transport
  and call interfaces: discovery at startup, signal-driven updates, every
  call state, `Answer`, `Hangup`, `Dial`, `SendTones`, the multi-call
  methods `HoldAndAnswer`, `ReleaseAndAnswer` and `HangupAll`, `RejectSCO` /
  `Activate`, friendly errors, and recovery after the gateway disappears and
  after the bus connection is lost.
- **`bluetooth_sim`** – the BlueZ monitor against a simulated `org.bluez`:
  adapters, paired and connected phones, profile changes, removal.
- **`pbap_sim`** – the PBAP client against a simulated `org.bluez.obex`:
  session creation with the `pbap` target, `Select`, `PullAll` with transfer
  tracking and clean-up of the transfer file, the fallback when a phone
  rejects the field filter, call-history phonebooks (combined and separate),
  the access-denied path, the optional on-disk cache, and the single-entry
  operations `GetSize`, `List`, `Search` and `Pull` (which the client
  implements but the interface does not use yet – it downloads with
  `PullAll` and searches locally).
- **`control_bus`** – the single-instance and remote-control code on a
  private `dbus-daemon`: the first process owns the name, a second one is
  refused instead of queueing, `--toggle-dialer` / `--show-dialer` / `--quit`
  requests reach the first process, and the name is free again after it
  exits. (Needs `dbus-daemon` on the path.)
- **`pipewire_live`** – the audio actor against a real PipeWire daemon:
  muting and unmuting a node and reading the state back, suspending and
  resuming it, creating and removing a link. The nodes are null devices
  created by the script, not Bluetooth nodes. A third test runs BlueCall's
  audio thread against a stand-in for a phone's Bluetooth card
  (`tests/support/fake-bt-card.c`, a small PipeWire client the script
  builds with `cc`; it offers the profiles `off` and `audio-gateway` and
  reads requests with the same call PipeWire's Bluetooth plugin uses). It
  checks that *To phone* asks the card for `off` and then for
  `audio-gateway` again, in that order, unsaved, and that WirePlumber does
  not undo or repeat either request. It cannot show that a real Bluetooth
  card then closes the audio link, or what a phone does next; that is on
  the hardware checklist.

The simulated services follow the interfaces in PipeWire's `telephony.c`
and BlueZ's `org.bluez.obex` API documents. They prove that BlueCall speaks
those interfaces consistently; they cannot prove that a given phone behaves
the way the simulation does.

### Interface runs (development simulation)

```sh
cargo build --features sim
scripts/dev-sim.sh incoming /tmp/shots                               # X11 (Xvfb)
BLUECALL_SIM_BACKEND=wayland scripts/dev-sim.sh incoming /tmp/shots  # Wayland (headless sway)
```

Scenarios: `incoming`, `outgoing`, `waiting`, `dialer`, and four that end a
call while the card is expanded: `end-hangup` (hung up from the laptop),
`end-remote` (the other side hangs up), `end-link` (the phone's Bluetooth
link drops) and `end-service` (the telephony service goes away). Each starts
the real application against the simulated services in a private session,
drives it along a scripted timeline and saves screenshots of the real
windows. Two more exist for the memory work described below: `reopen` (the
same call and the dialer twice, with a pause long enough for the hidden
windows to give their resources back in between) and `bench` (a long
timeline that records memory and CPU at fixed points instead of taking
screenshots).

For this release all of these scenarios ran to completion on X11 (Xvfb, no
window manager) and on Wayland (sway 1.12 headless, a real
`zwlr_layer_shell_v1` implementation, with a 44 px bottom bar). Checked from
the screenshots and window geometry:

- the pill is 312 × 76 and the card 348 × 432 logical pixels;
- both sit 24 px from the right edge and 24 px above the panel (Wayland) or
  the screen edge (X11 without a panel);
- the window shrinks back when the card collapses and is unmapped after the
  call;
- the dialer is 400 × 660 and is not opened by any call event.

**Not covered:** KWin. The layer-shell protocol is the same one KWin
implements, but the interface has not been run on a Plasma session.

### Pointer checks (development simulation)

Run in a sway 1.12 session with a real pointer (sway on an Xvfb display,
the pointer driven with `xdotool`), the Breeze GTK theme, and the simulated
phone. These are not hardware tests and KWin was not involved.

- **Input after a call ends with the card open.** For each of the four
  `end-*` scenarios: while the card is expanded the application has two
  layer surfaces (the card and the transparent one that catches outside
  clicks); as soon as the call has ended only the card is left, and a click
  on another program's button registers; after the card has gone no layer
  surface is left, five clicks out of five register, and a click on a key
  of the dialer is delivered. Before the fix the outside-click surface
  stayed mapped in all four scenarios and no click got through.
- **Header buttons.** 20 single clicks on Settings (spread over the
  button) opened Settings 20 times and 20 single clicks on Close closed the
  dialer 20 times, the window never moving; dragging by the title and by
  the empty part of the header moved the window by exactly the pointer's
  travel.
- **Keypad position.** With the number empty, one digit, two digits, one
  matching contact, several matching contacts, no match, and while deleting
  digits one by one, the four key rows stayed at the same pixel rows and
  the keys rendered identically (13 states).
- **No other change.** Every screenshot of every scenario was compared
  pixel by pixel with the same run of the previous build, on X11 and on
  Wayland: the only differences are inside the keypad page, between the
  number hint and the call button.

### Release binary without a phone

The release binary was run as an ordinary user in a private session on X11
(Xvfb) and on Wayland (headless sway), on a machine with no Bluetooth
adapter and no PipeWire daemon:

- `bluecall --background` stays running and maps no window;
- a second `bluecall --background` exits with status 0 and the first
  instance keeps the bus name;
- `--show-dialer keypad` opens the 400 × 660 dialer, `--toggle-dialer`
  hides it, `--quit` ends the process with status 0;
- the status line reads *Bluetooth unavailable*, calling is disabled and
  `bluecall --diagnose` lists the missing services as problems;
- on Wayland the diagnostic reports the layer-shell backend;
- no settings or cache file is written.

### Memory and CPU

Measured in the same sandbox as everything above: software rendering
(Mesa llvmpipe), headless sway or Xvfb, no Bluetooth adapter, simulated
phone where a call is involved. **Nothing was measured on real hardware.**
With a GPU driver the absolute figures will be different; software
rendering compiles its shaders inside the process, which is most of what a
window costs here.

Figures are resident memory (`VmRSS`, MiB) of the build before and after
hidden windows started giving their resources back
([ARCHITECTURE.md](ARCHITECTURE.md#hidden-windows)), taken with the same
script in the same state of the machine.

Release binary, no phone (`/usr/bin/time -v`, `ps`, `smem`):

| State | Wayland before → after | X11 before → after |
|---|---|---|
| background for 5½ min, no window shown yet | 44.5 → 44.5 | 118.1 → 118.0 |
| dialer open | 245.3 → 245.5 | 243.3 → 242.5 |
| dialer closed for 60 s | 239.3 → 165.9 | 237.3 → 162.9 |
| opened and closed again, 60 s later | 239.5 → 170.5 | 237.5 → 168.1 |
| CPU time over 5 min in the background (10 ms resolution) | 0 ms → 0 ms | 0 ms → 0 ms |

Development build with the simulated phone (`bench` scenario):

| State | Wayland before → after | X11 before → after |
|---|---|---|
| started, idle 3 min | 45.1 → 45.5 | 118.6 → 118.9 |
| call active, audio on the laptop | 226.4 → 226.3 | 225.3 → 225.4 |
| same call, audio on the phone | 226.4 → 226.3 | 225.3 → 225.4 |
| after 10 transfers there and back | 226.4 → 226.3 | 225.3 → 225.3 |
| 60 s after the call ended | 226.3 → 170.5 | 225.1 → 161.0 |
| 60 s after 20 further calls | 222.3 → 160.8 | 222.3 → 165.1 |
| dialer open afterwards | 304.5 → 238.2 | 276.3 → 238.9 |
| 60 s after the last window closed | 304.1 → 179.4 | 275.4 → 178.8 |
| peak (`VmHWM`) | 303.1 → 236.9 | 275.1 → 237.7 |

- Memory does not grow with the number of calls or transfers in either
  build.
- A heap profile (heaptrack) of the earlier build had 162.6 MB allocated at
  exit, of which about 0.05 MB came from BlueCall's own code, about 2 MB
  from GTK's widgets and style data, and the rest from the renderer and the
  graphics driver. That is why the work went into hidden windows.
- What remains after the windows are released is the graphics context GTK
  keeps for the display connection and the driver libraries it mapped;
  neither can be released by an application.
- The first frame of a window shown after a release took 36–39 ms instead
  of 20–29 ms. Within 30 s of hiding, and during a call, nothing changes.
- The X11 figure before any window is shown is higher because GTK's X11
  backend sets up OpenGL when it opens the display.
- Reading a phonebook now converts one card at a time. With generated
  phonebooks (not a real phone's) the peak memory of the conversion went
  from 20.4 to 12.0 MiB for 1,500 contacts with 774 photos, and from 2.6 to
  1.8 MiB for 300 contacts with 90 photos.

Checks that the interface is unchanged:

- every scenario listed above ran with both builds on Wayland and on X11
  and exited with status 0. On Wayland all 67 screenshots are byte for byte
  identical between the builds. On X11 65 of 67 are; the other two are the
  collapsing pill caught one pixel row apart (124 or 125 px high), which
  the earlier build also does from one run to the next;
- `reopen`: the screenshots taken after the windows had been released and
  shown again are byte for byte identical to those taken before, on
  Wayland and X11, with the default renderer, with `GSK_RENDERER=cairo` and
  with `GSK_RENDERER=vulkan` (Mesa lavapipe), and with
  `G_DEBUG=fatal-criticals`.

### Packaging

Done in a Fedora 45 userland (rpm-build 6.1, dnf 5.4) without a desktop
session:

- `scripts/build-rpm.sh` built `bluecall-0.1.0-1.fc45.x86_64.rpm` and the
  source RPM from the two source archives, with cargo offline. The spec's
  `%check` validates both desktop entries and fails the build if the binary
  accepts `--simulate`.
- `dnf install ./bluecall-0.1.0-1.fc45.x86_64.rpm` installed it, `rpm -V
  bluecall` reported no differences, `bluecall --version` and
  `bluecall --diagnose` ran from `/usr/bin`, and `dnf remove bluecall`
  removed every file again.
- `install.sh` and `uninstall.sh` were run per user (default prefix, a
  prefix containing a space, `--no-autostart`, `--purge`) and with
  `--system`, checking the files written and removed each time.

**Not covered:** installing on a real Fedora 45 KDE machine and logging in,
so the autostart entry and the application-menu entry have been validated
(`desktop-file-validate`) but not seen working in Plasma.

## 2. Hardware tests (not performed)

Needed: a Fedora 45 KDE laptop with Bluetooth, an Android phone with a SIM,
and a second phone to call from. Install the RPM, pair the phone, enable
*Phone calls* and *Contact sharing* for the laptop.

Record the phone model, Android version and the output of
`bluecall-diagnose` with the results.

### Connection

- [ ] After login the tray icon appears and no window opens.
- [ ] Status goes to *Ready* once the phone is connected.
- [ ] Switching Bluetooth off on the phone changes the status within a few
      seconds; switching it on again returns to *Ready* without restarting
      BlueCall.
- [ ] With *Phone calls* disabled on the phone the status is *HFP
      disconnected*, not *Ready*.
- [ ] `bluecall-diagnose` reports no problem when everything is connected.

### Incoming call

- [ ] The pill appears at the bottom-right, above the Plasma panel, without
      taking keyboard focus from the active window (keep typing in an
      editor while the phone rings).
- [ ] It shows the caller's name (contact known), or the number, or
      *Unknown caller* for a withheld number.
- [ ] **Answer** connects the call; audio plays through the laptop and the
      other side hears the laptop's microphone.
- [ ] The timer starts at 00:00 when the call connects.
- [ ] **Decline** rejects the call; the pill shows *Call ended* and
      disappears.
- [ ] If the caller hangs up while ringing, the pill disappears.
- [ ] Answering on the phone itself is reflected on the laptop.

### Active call

- [ ] Clicking the pill expands the card; the arrow and a click outside
      collapse it.
- [ ] **Mute**: the other side hears nothing; **Unmute** restores it.
- [ ] **To phone**: audio moves to the handset, the call stays up, the
      status line says *Audio on phone*.
- [ ] **To laptop**: audio returns to the laptop.
- [ ] After **To phone**, end the call and place or receive another one:
      its audio is on the laptop again.
- [ ] **End call** hangs up on both sides.
- [ ] Hanging up on the other side ends the call on the laptop.
- [ ] A second incoming call shows the *Call waiting* banner; Answer and
      Decline work.
- [ ] End a call while the card is expanded – hang up on the laptop, hang
      up on the other side, switch Bluetooth off on the phone – and click
      around the desktop straight away: every click works.

### Outgoing call and keypad

- [ ] Dialling a number from the keypad starts the call on the phone; the
      pill shows *Calling…* and the timer starts only when answered.
- [ ] DTMF: call an automated menu and navigate it with the keypad.
- [ ] Contact suggestions appear while typing digits; the keys do not move.
- [ ] Settings and Close in the dialer's header react to the first click;
      dragging the header elsewhere moves the window.

### Contacts and call history

- [ ] The Contacts tab loads the phone's contacts (accept the prompt on the
      phone); names with non-ASCII characters and contacts with several
      numbers are correct; photos appear when the phone sends them.
- [ ] Declining the prompt on the phone gives the *access denied* message.
- [ ] Recents lists incoming, outgoing and missed calls with correct times;
      the filters and redial work.

### Robustness

- [ ] Suspend and resume the laptop: BlueCall returns to *Ready* once the
      phone reconnects.
- [ ] `systemctl --user restart pipewire wireplumber`: BlueCall returns to
      *Ready* by itself.
- [ ] `sudo systemctl restart bluetooth`: same.
- [ ] Leave it running for a day: check memory and that idle CPU usage is
      zero (`top -p $(pidof bluecall)`).
- [ ] Note the memory during a call and again a minute after it ended
      (`ps -o rss= -p $(pidof bluecall)`); the next call's pill must appear
      as promptly as the first.
- [ ] Multi-monitor and fractional scaling: the pill is on the chosen
      monitor at the right distance from the corner.
