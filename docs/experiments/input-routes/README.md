# Can simulated input be told apart, and held?

Measured on macOS 27.0.1 (26A434), Apple silicon, 28 December 2026, with a fake agent and a dummy
window. "Seen" is how many of the events each kind of tap saw while only looking.

| How the agent acts | sent | HID tap | session tap | annotated session tap | stopped by a tap |
|---|---|---|---|---|---|
| `CGEventPost` at the HID level | 9 | 9 | 9 | 9 | 9 of 9 |
| `CGEventPost` at the session level | 3 | 0 | 3 | 3 | 3 of 3 |
| `CGEventPost` at the annotated level | 3 | 0 | 0 | 3 | 3 of 3 |
| `CGEventPostToPid`, mouse | 30 | 0 | 0 | 30 | 30 of 30 |
| `CGEventPostToPid`, keys | 30 | 0 | 0 | 30 | 30 of 30 |
| private `SLEventPostToPid` (SkyLight) | 30 | 0 | 0 | 30 | 30 of 30 |
| keys at the HID level | 25 | 25 | 25 | 25 | 25 of 25 |
| **`AXPress` through Accessibility** | 5 | 0 | 0 | 0 | **0 of 5** |
| **setting `AXValue`** | 1 | 0 | 0 | 0 | **0 of 1** |

- **Whose is it?** Every simulated event had the sender's process ID in
  `kCGEventSourceUnixProcessID`. Writing 0 into that field of a new event changed nothing: macOS puts
  the real one back. Real mouse and trackpad events had process 0 and user 0.
- **It can be forged, though** (`forge.swift`). If a program catches an event with a tap of its own,
  copies it, and writes 0 into the *copy*, that 0 stays, and the event passes for hardware on every
  route. Posted at the HID level it even moves macOS's counter of hardware events. This takes intent:
  none of the ten open-source agents that were looked at does it.
- **Replaying.** For the same reason, a caught event that is posted again still names the agent as its
  sender. It needs a new `CGEventSource` first.
- **Holes.** Accessibility actions are messages from one process to another, and no tap sees them.
- **Not tested.** Input from a virtual keyboard or mouse driver. It should look like hardware, since
  that is what such a driver is for.

The numbers are small. They show which routes a tap covers, not a failure rate.
