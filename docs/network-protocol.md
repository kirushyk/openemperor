# The original's network protocol

How `GAME.EXE` plays over a network, read from its disassembly (unpacked; addresses
are its own, and a file offset is the address less `0x400000`). It is here for reference: our
game does not speak it. What ours speaks instead is at the end. No traffic was captured, so what
follows is what the code says, not what was seen on a wire; what was not read is listed too.

## Transport

Everything goes over **UDP**; nothing is encrypted.

- The socket is opened at `0x5983c0` (`socket(AF_INET, SOCK_DGRAM)`), bound to its own port and
  to any address on a LAN, with `SO_BROADCAST` on and `SO_LINGER` at 0. It is served through
  window message `0x474` (`0x5985e0`): `recvfrom` of up to `0x8000` bytes, and a queue of sends
  drained with `sendto`.
- A LAN broadcast (`0x5984f0`) goes to `255.255.255.255` at the port in the word at `0x5c8a8c`,
  **4927**. Everything else goes to a user by their 10-byte id (`0x598200`), as two bytes of port
  and the rest of who they are.
- A packet is built in a buffer of `0xbb8` (3000) bytes followed by two 16-bit cursors, where
  writing has come to (`+0xbb8`) and where reading has (`+0xbba`). Numbers are little-endian.
- For play over the Internet only, `CHello` (`0x4c8e30`–`0x4c91f0`) opens a way through address
  translation: hello packets of the byte `0xbb`, a 16-bit attempt number and a short id, and
  after 10 s the same to the 20 ports above the one known.

The first 32-bit word of a packet is flags and a kind:

| Bits | Meaning |
| --- | --- |
| `0x80000000` with `0x10000000` | One of the messages of a game in progress |
| `0x10000000` alone | Sent once, not acknowledged |
| `0x40000000`, `0x20000000` | Carries times to work out latency from |

**Resending** (`MessageManager`, sending `0x4e93a0`, receiving `0x4e96b0`): a message to a user is
numbered from that user's own counter and a copy kept with the time it went. Every message coming
back says the last number that arrived; copies up to it are dropped, and what is left over is sent
again by a service every 200 ms.

## The LAN lobby

`CLANLobby` (service `0x4da120`). Each copy says it is there every 2000 ms by broadcast
(`0x4dadd0`). A lobby packet is the flags `0x10000000`, a 32-bit type and its data; the types'
jump table is at `0x4dac4c`:

| Type | Message | What is done |
| --- | --- | --- |
| `0x2001` | `LL_PING_REQUEST` | Answered (`0x4dac90`) with a `0x2002`, unless one is in another channel |
| `0x2002` | `PING_RESPONSE` | `0x17c` bytes: the user (`0x6c` bytes: name, id, address) and the channel (its game's name, owner, how many are in it); fills the lists of users and games |
| `0x2003` | `JOIN_REQUEST` | Carries the user. Turned down if its network version is not the host's or the game is full |
| `0x2004` | `JOIN_RESPONSE` | One byte: accepted or not |
| `0x2005` | `I_AM_LEAVING` | The user is taken out; if it was the host, the next one is chosen |
| `0x2006`–`0x2009` | `CHAT_MESSAGE` | Chat and actions, public and private |
| `0x200a` | `CHANGE_REQUEST` | A guest asks the host for a change of the set-up, below |
| `0x200b` | `LL_SETTINGS_CHANGE_UPDATE` | The host tells everyone of a change |
| `0x200c` | `CHANGE_DENIED` | The host will not have it |
| `0x200d` | `gSetupInit` | The whole set-up, `0x5ec` bytes, for one who has just joined |
| `0x200e` | `LL_KICK` | Puts the guest out of the game |

### The set-up's changes

A guest never changes the set-up itself: it asks the host (`0x47ca90`), and what the host tells
everyone is what each applies (`0x47cdb0`, jump table `0x47d624`). A change is a byte for its kind,
four for its data's size, the id of the player it is about, and the data:

| | | | |
| --- | --- | --- | --- |
| 1 accept | 2 color | 3 house | 4 two subhouses |
| 5 a computer's house | 6 its subhouses | 7 computers added, or taken away | 8 map |
| 9 money | 10 units | 11 tech level | 12 worms |
| 13 crates | 14 fog of war | 15 prebuilt | 16 allies * |
| 17 harvester truce * | 18 bases * | 19 short game * | 20 multi-engineer * |
| 21 the host starts | 22 keep alive | 23 co-op set up | 24 co-op loaded |
| 25 co-op house | 26 co-op difficulty | 27 co-op movies | 28 co-op starts |

Those marked * are read and nothing is done with them. Any change but accept takes back everyone's
acceptance (`0x535580`), and the game starts only once all have accepted. A guest answers 28 with
a message of type 30, that it has started.

## Getting under way

`CNetworkAdmin` takes over once the host starts (`0x508860`–`0x509a90`): `ADMIN_HELLO` from the
host, `JOIN_REQUEST` and `JOIN_CONFIRM`, then each loads the map, telling the others how far it has
come (`0x508d10`, `0x508f00`), says `CLIENT_READY`, and starts on the host's `GAME_START`.

## The game itself: lockstep

Only **orders** go over the network, never where things are: each copy runs the same simulation
from the same random seed (`0x5081a0`).

- Every frame a copy sends what its player ordered, for a frame some way ahead: the *order delay*.
  A frame runs only once every side's orders for it are in; until then the game stalls.
- Up to eight sides. Guests send to the host, which passes the orders on (`0x50a840`); a message of
  kind 1 (`0x50a7a0`) carries one side's, kind 3 several sides'. An order message begins with
  `frame × 16 + side`.
- Kind 2 is administration (`0x50a990`). Every 10 000 ms each copy tells the host its frame rate
  and worst latency (`0x101`). The host takes the slowest rate, at least 10, and the worst latency,
  at most 2000 ms, and answers with an order of type `0x2b`: the rate all are held to and the order
  delay, `max(3, latency × rate × factor)` frames.
- A stall is shown after 5 s, then counted down, and whoever still does not answer is dropped
  after 90 s on a LAN, 30 s on the Internet (`0x507de0`, `0x5081a0`).
- The order itself (`0x50b620`, sent by `0x50aa90`) is one of ten layouts chosen by its type, 0 to
  `0x30`, from the table at `0x50b9a8`: where from, side, kind, a place of three floats, an object,
  a count and as many objects' numbers. The fields are XORed with one of ten bytes at `0x60bae8`,
  `01 0b 6f 02 38 22 1a 4d 57 2b`, chosen by the order's frame.
  An order the same as the last is not sent twice.

## The co-op campaign

Two play the campaign of one house, as game type 3.

**Setting up.** The lobby is the same one. The host chooses the house, the difficulty and whether
movies play (changes 25 to 27), or an earlier game: each side keeps one in
`SAVED_GAMES\CoopCampaignAutoSave.igc`, and the two are let in only if its seed and the sum of the
two names' letters are the same for both (changes 23 and 24).

**Between battles** the two copies go through the same screens together. Each sends the other lines
of text, `command,a,b,c` (sent by `0x496b10`, read by `0x49e420`, jump table `0x49ea1c`):

| | | | |
| --- | --- | --- | --- |
| 0 asks to join | 1 the host's house and seed | 2 quits | 3 ping, each 6000 ms |
| 4 clicked a territory | 5 clicked the reserve | 6 is over a territory, `0xff` none | 7 zoom back |
| 8 attack | 9 resign | 10 accept the briefing | 11 back from it |
| 12 force a win | 13 the briefing's units | 14–16 unit shown: back, next, previous | 17 accept the score |
| 18 a canned message | 19 skip the movie | 20 choose the brother (Harkonnen) | 21 received |

All but 3, 6 and 21 are answered with a 21, and what is outstanding is counted at `0x7bcd10`.

**In a battle** it is the same lockstep.

- The two humans have a side each, of the same house, allied with each other: the scripts' `F14`
  is the first human side and `F15`, `GetSecondPlayerSide`, the other. `F2`, `Multiplayer`, is true
  (`0x4f0182`). Outside a co-op game `F15` reports a parser error and gives the player's.
- The second human side is given an MCV at its own start unless its set-up says it has a base
  (`0x47e9e0`), and each side starting units, of two amounts by whether it is human (`0x4812b0`).
- Where a script asks something of the human side, it is asked of both and true if it is of either,
  and an amount is given to each; some functions take one of the two at random.
- The start scripts bring the second player a gift of units at their 49th update.

## Not traced

The layouts of the users' and channels' structures inside `0x2002` and `0x200d`; the Westwood
Online lobby and its server's messages; which order type is which command; the loading messages'
fields; voice and chat inside a battle; who wins when one of two co-op players has lost everything.

## What ours speaks instead

Nothing of the above goes between two copies of OpenEmperor; `src/net.rs` has its own protocol, of
the same shape where the shape is what players see.

**Finding a game.** A host answers on the first free UDP port of 48927–48934. Who looks for games
sends `OpenEmperor?` to all of these every 2000 ms, by broadcast and to its own machine, and is
answered with the host's name, map, how many are in of how many, a TCP port and the SHA-256 of the
host's certificate. This is all that goes unencrypted.

**The link** is TLS 1.3 over TCP by macOS's Network and Security frameworks (`shim/macos_tls.m`).
The host makes a P-256 key and a certificate signed by itself for each game, kept in memory alone.
A guest takes no certificate but the one whose fingerprint was announced. The announcement itself
is not signed, so the first four bytes of the fingerprint show on everyone's setup screen as
`Game 1A2B3C4D`: they are the same for all unless somebody stands between. Guests talk to the host
alone, each message a 32-bit length and its bytes as `save.rs` writes a saved game's.

**Setting up.** A guest says its version, name and a sum of what its game is played with: the maps,
the system and processor (whose sums of fractions may differ) and the options that bear on a
battle. The host refuses who differs. A guest then asks for a side (`Wish`) and accepts; the host
tells all how the whole room is after each change, which takes back every acceptance. The host
starts once all have accepted, with the seed; each loads, and the battle begins when all have.

**In a battle** it is lockstep as the original's, but passed on by the host. The battle goes in
steps of 1/60 s at the host's pace, four to a turn. Each sends its orders for the turn two ahead;
the host puts everyone's together and sends them to all. An order is an `Order` of `game.rs`, carried
out by `Game::obey` for the side it came from, and only with that side's units. Every eighth turn
each sends a sum of its units, money and chances too; if they differ, all are told that the games
are out of step, and the battle ends. A stall is shown after 5 s, and who says nothing for 90 s is
dropped.

**Leaving.** Who retreats or is gone loses all their side has, in the same turn for all. A host who
is out goes on passing on the guests' orders for as long as the program runs. If it is gone
altogether, a single guest plays on alone, and several go back to the lobby.

**The co-op campaign** is hosted from the same lobby (`Room::is_campaign`), the host choosing the
house and the difficulty, which is the computer's as in a skirmish. Both go through the movies,
the count after a battle and the new units at their own pace. What bears on the campaign is a
`Step` of `game.rs`: picking a territory, going to a briefing, back, or into the battle, giving a
territory up, taking a side. It goes to all in the host's order, and waits where a copy is still
behind, so either player may do each. Each step names what it is about, so that one that comes
second does nothing.

In its battles the second player owns the things of owner 2, after the first and the enemy, of
the same house and allied. `F2` is true, `F15` gives side 14, and what a script asks of or gives to
side 0 it does of or to both; what it puts down for side 0 is the first player's. The second has an
MCV beside the first player's start, 320 units across the map, where we do not know the
original's place; and in a battle for a territory starting units and reinforcements as the first.
Both win and lose together, and a retreat is a defeat for both. Scripts that wait for the camera go
by one that only scripts move. When one is gone, what they had is the other's, who goes on alone.
No saved games are kept of a campaign for two.

There is no chat, no joining by an address, and no link on Linux or Windows yet.
