# Better Solitaire help

## The games

Pick a game from the menu in the toolbar (or the Game menu on a Mac):

- **Klondike**: the classic. Build the four suits up from Ace to King.
- **Pyramid**: clear a pyramid of cards by pairing cards that add up to 13.
  See **Pyramid** below.
- **FreeCell**: every card face up, four free cells to work with. See
  **FreeCell** below.
- **Spider**: two decks, ten columns; build each suit from King down to
  Ace to clear it. See **Spider** below.

Like the other choices, it applies to your next game, or straight away if you
have not moved yet.

## The goal

In Klondike, move all 52 cards to the four foundation piles at the top right,
one pile per suit, in order from Ace up to King.

## The table

- **Stock** (top left): the face-down pile you draw from.
- **Waste** (next to the stock): cards you have drawn. Only the top card can
  be played.
- **Foundations** (top right): where you build each suit from Ace to King.
- **Tableau** (the seven columns): build downward in alternating colors, for
  example a red 7 on a black 8. Face-down cards turn over when uncovered.

## Rules

- On the tableau, a card goes on the next higher card of the opposite color.
- You can move a whole face-up run (like 9, 8, 7) together.
- Only a King, or a run starting with a King, can go into an empty column.
- When the stock runs out, click its empty spot to turn the waste back over
  and go through it again. There is no limit on passes.

## Draw 1 or draw 3

- **Draw 1**: each click on the stock turns over one card. Easier.
- **Draw 3**: each click turns over three, and only the top one is playable.
  Harder, because the cards in between are only reachable on later passes.

The setting applies to your next game. If you have not moved yet, it switches
the current deal straight away.

## Difficulty

Pick a level in the toolbar (or in the Game menu on a Mac):

- **Easy**: always winnable. Straightforward play usually gets there.
- **Medium**: always winnable, but it takes some care.
- **Hard**: always winnable, but only with real planning.
- **Classic**: a random shuffle, like classic solitaire. It might not be
  winnable at all.

How the levels are decided: every Easy, Medium and Hard deal has been proven
winnable by the game's solver. Then a simple computer player, one that can
only see what you can see, plays each deal many times. The further it tends
to get, the easier the deal. Draw 1 and draw 3 are graded separately.

Like the draw setting, a new level applies to your next game, or straight
away if you have not moved yet.

## Pyramid

28 cards are dealt face up in a pyramid of seven rows, each card partly
covered by the two cards below it. The other 24 cards are the stock.

- A card is **free** once both cards covering it are gone. The bottom row
  starts free.
- Remove free cards in **pairs that add up to 13**: Ace (1) and Queen (12),
  2 and Jack (11), 3 and 10, 4 and 9, 5 and 8, 6 and 7.
- A **King** (13) is removed on its own.
- Click the **stock** to turn a card onto the waste. The top waste card is
  free too, and pairs with a pyramid card the same way.
- When the stock runs out, click it to turn the waste back over. You get
  **three passes** through the stock in all (shown under the stock).
- **Clear the pyramid to win.** Cards left in the stock or waste don't
  matter.

To pair cards, click one and then its partner, or drag one onto the other.
If a card has only one possible partner on the table, clicking it pairs them
straight away. Click a King to remove it.

Hint, Undo, Am I stuck?, the trash can, rage quit and records all work in
Pyramid too, and Easy, Medium and Hard deals are always winnable.

## FreeCell

All 52 cards are dealt face up into eight columns. Above them are four
**free cells** (on the left) and the four **foundations** (on the right).

- Build the foundations up by suit, Ace to King, as in Klondike.
- In the columns, build down in alternating colors (a red 6 on a black 7).
- Each free cell holds any one card, for as long as you like.
- Any card can go into an empty column.
- You can move a run of cards together if there is room to do it one card
  at a time through the free cells and empty columns: each empty free cell
  adds one card, and each empty column doubles it.
- Cards nothing else could be built on go up to the foundations by
  themselves. When everything left is in order, the rest goes up too.

Click a card (or the top of a run) to send it to the best place: a
foundation, a card to build on, an empty column, then a free cell. Or drag
it where you want it.

Almost every FreeCell deal can be won, so Easy, Medium and Hard differ in
how much planning a deal takes. There are no surprise trash-can deals in
FreeCell.

## Spider

Spider uses two decks (104 cards), in 1, 2 or 4 suits: pick with **Suits**
in the toolbar (or the Game menu on a Mac). One suit is the gentlest; four
suits is hard.

- Ten columns are dealt 54 cards, only the top card of each face up. The
  other 50 wait in the **stock**, top left.
- Any card can go on the next higher card, whatever its suit. But only a
  run in **one suit** (like 9, 8, 7 of hearts) moves together.
- Any card or one-suit run can go into an empty column.
- A face-down card turns over when it is uncovered.
- Build a full run of one suit from King down to Ace and it clears off the
  table. **Clear all eight runs to win.**
- Click the stock to deal ten more cards, one onto every column. You can
  only deal when no column is empty. Five deals in all.

Click a card (with the cards on top of it, if they are a one-suit run) to
move it where it fits best: onto a card of the same suit if possible, then
onto any card that fits, then an empty column. Or drag it.

Easy, Medium and Hard are always winnable with 1 or 2 suits. Four-suit
deals are too hard for the game's solver to prove, so 4 suits always deals
at random (hints are best guesses there). There are no surprise trash-can
deals in Spider.

## Moving cards

- **Click** a card to send it to the best spot: its foundation if it fits
  there, otherwise a column it can go on.
- **Drag** a card or run to put it exactly where you want.
- When every card is face up and the stock is empty, the game finishes itself.

## Hints

Click **Hint** or press **H**. The move is outlined in gold with an arrow
showing where it goes.

Hints come from the solver, which looks for a way to actually win from your
current position, so a hint points you toward a win rather than just any legal
move. Hints prefer moves on the table; they only say to draw from the stock when
no move on the table leads to a win.

If there is no proven win from your position, the hint says so and suggests its
best guess instead:

- "This game can't be won from here." The solver checked every possibility.
- "No sure win found in time." The solver ran out of time before it could
  decide.

## What "winnable" means

The solver decides whether a game can be won by someone who could see every
face-down card. That is the standard way to define a winnable deal. You can't
see those cards, so even good play sometimes turns a winnable game into an
unwinnable one, and a few deals can never be won at all.

Roughly 9 in 10 draw-1 deals are winnable; draw-3 has more losers.

## Records

The game keeps your records separately for each level and for each game
(Klondike draw 1, Klondike draw 3, Pyramid, FreeCell, and Spider with 1, 2
or 4 suits): games played and won, your win rate, your current and best winning
streaks, and your best time, fewest moves, and highest score (from wins).

Beat a record and the win box shows a gold ribbon for it. Your first win at a
level gets its own ribbon too.

A game counts once it is over and you made at least one move: a win, starting
a new game partway through, or a rage quit. Surprise trash-can deals don't
count, since they can't be won. Once a game is won, it's over: Undo is off.

See them all in **Records** (in the Game menu on a Mac), where you can also
reset them.

## Scoring

In Klondike:

- Waste to tableau: +5
- Any card to a foundation: +10
- Turning over a tableau card: +5
- Foundation back to tableau: -15
- Turning the waste back over: -100 in draw 1, -20 in draw 3
- Time: -2 points every 10 seconds
- Winning in 30 seconds or more earns a time bonus

In FreeCell, each card to a foundation earns +10, with the same time
penalty and win bonus.

In Spider, each card turned over earns +5 and each run cleared +100, with
the same time penalty and win bonus.

In Pyramid:

- Each card removed from the pyramid: +5
- Each card from the waste used in a pair: +2
- Turning the waste back over: -20
- The same time penalty and win bonus as Klondike

The score never goes below zero. Undo restores your score but still counts as a
move.

## Quitting partway through

Quit in the middle of a game and it is waiting for you the next time you
open Better Solitaire, exactly as you left it, Undo included. The clock
picks up from where it stopped at your next move, so time away doesn't
count. A game left this way isn't counted as given up.

## Finding out afterward

When you give up on a game, by starting a new one or with rage quit, the
game works out what became of it and tells you:

- whether you could still have won,
- or which of your moves made it unwinnable,
- or, for Classic deals, whether it could never have been won at all.

## The trash can

Every so often, an Easy, Medium, or Hard game starts with a surprise: the
deal could never have been won, and the game knows it, so every card goes
straight into a trash can. Click **Deal me a real one** for a proper game,
or tip the can upside down and shake the cards back out (click **Shake them
back out**, or click the can) if you want to try the impossible.

In Settings you can also turn on the **mid-game trash can** (it is off to
start with). Then, now and then, when your moves have made an Easy, Medium,
or Hard game impossible to win, the cards get thrown out the same way. Shake
them back out to put every card back where it was, and undo your way out.

Classic games never use the trash can: an unwinnable deal is part of the
risk.

## Am I stuck?

After you have played a game for at least 3 minutes and 30 moves, **Am I
stuck?** becomes available. It tells you whether your game can still be won,
without giving away how. (Use **Hint** if you want a move.)

## Winning

Win a game and the cards celebrate, in one of ten ways picked at random
(every one comes up before any repeats): a cascade, fireworks (rockets go
up, burst, and fling the cards out), a fountain, champagne (the cork pops
and the cards gush out of the bottle), dominoes (the whole deck stood in a
row along the bottom, then toppled), balloons (each card floats off on its
own), the dog's victory lap (with a trophy), rocket liftoff (each pile
blasts off), a disco (lights down, mirror ball, every card dancing), or a
house of cards that wobbles and falls. Click the table to skip it.

## Rage quit

Had enough? **Rage quit** gives up with style. First the table shakes harder
and harder while everything turns red; then, in one of many ways picked at
random (every one comes up before any repeats, and never the same one twice
in a row): a punch that cracks the table, an arm that sweeps it clear, a
kick, a table flip, a karate chop that splits the table in two, a gust of
wind, a cat with opinions, a chainsaw, a nuke, an axe, a spray of bullet
holes, a tornado, a black hole, a wrecking ball, a fire, a giant foot, a dog that
makes itself at home, or a firework that tips over and skitters round the
table setting off the others. Then you find out whether you could still have won, or whether the
game was already lost (or never winnable at all).

## Keyboard

- **H**: hint
- **F1**: this help
- **M**: sound effects on or off
- **Cmd+Z** (Ctrl+Z on Windows and Linux): undo
- **Cmd+N** (Ctrl+N): new game
- **Cmd+,** (Mac): settings
- **Cmd+=** and **Cmd+-** (Mac): larger and smaller cards

## Menus

On a Mac, everything lives in the menu bar at the top of the screen:

- **Better Solitaire**: About, Settings, Hide, Quit.
- **Game**: New Game, Undo, Hint, Rage Quit, Am I Stuck?, Records, Klondike,
  Pyramid, FreeCell or Spider, Draw 1 or Draw 3 (Klondike), Spider's
  suits, and the difficulty level.
- **View**: Appearance, Larger Cards, Smaller Cards.
- **Help**: this help.

On Windows and Linux, the same things are in the toolbar: Appearance, Options,
Records, and Help.

## Settings

- **Card size**: the slider in the toolbar (and Larger/Smaller Cards in the View
  menu on a Mac). Cards are drawn fresh at every size, so they stay sharp.
- **Card animation speed**: from slow to instant.
- **Dealing**: how a new game is dealt. **Surprise me** (the starting
  choice) picks a different way each game; or always use one: **Classic**
  (straight from the deck), **Dealer's hands**, **UFO** (beamed down),
  **52-card pickup** (the whole deck goes up and every card lands exactly
  where it belongs), **The dog fetches them**, **Magician** (a tap of the
  wand and a puff of smoke), **Card cannon**, **Raining cards**, **Reverse
  tornado**, **Croupier's rake**, **Carrier pigeons**, or **Card shark** (the
  deck spread in a ribbon across the table, a wave rolled down it, then
  each card flicked off it and spun into place). Instant animation speed skips
  the show.
- **Let celebrations fly outside the window**: when you win, cards can fly
  across your whole screen. Clicks pass straight through them. Click the table
  to skip the celebration. On a Linux Wayland desktop this needs XWayland,
  which the game uses automatically when it's installed.
- **Sound effects** and **Volume**: turn the sounds off, or press **M**
  any time. Moving the volume slider plays a sample at the new level.
- **Advanced…**: every sound in the game, grouped. Press **Play** to hear
  one, and untick any you don't like: just that sound stops playing.

## Appearance

Choose the card faces, the card back, and the table:

- **Classic**: the standard look.
- **Large print**: big corner numbers with the suit beside them, easy to read
  when cards are small or tightly stacked.
- **High contrast**: pure black and a brighter red on plain white, heavy
  numbers, a black edge, and no tints or gold. Every deck sticks to two
  colors, red and black.
- **Minimal**: a big number and suit in the corner and one large suit symbol
  in the middle.
- **Jumbo**: the biggest corner number and suit, filling the part of each
  card that shows in a column, with small art in the middle. Phones and
  tablets start with it.
- **Card backs**: six colors and patterns, or **your own picture** (a photo
  of the dog, say): click **Choose a picture...** under Card back. Then pick
  how it fits:
  - **Stretch** stretches or shrinks it to fill the back exactly; the
    picture may look squashed.
  - **Fill** fills the back keeping the picture's shape; the edges may be
    cropped.
- **Table**: green, blue or red felt, wood, slate, or a casino pattern.
- **Your own picture on the table**: click **Choose a picture...** under
  Table, or drop a picture file onto the game window. Then pick how it
  covers the table:
  - **Stretch** fills the table exactly; the picture may look squashed.
  - **Fill** fills the table keeping the picture's shape; the edges may be
    cropped.
  - **Tile** repeats the picture at its own size.

  The game keeps its own copy of each picture, so moving or deleting the
  original is fine. Pictures can be PNG, JPEG, GIF, WebP or BMP.

Your choices are remembered the next time you play.

Red suits use a bright red so they stand out clearly from black ones.

## Deal numbers

Every game shows its deal number and level in the status bar at the bottom
of the window, next to the time, moves and score. The same number always
produces the same deal.

## Coming soon

- **More games**, such as TriPeaks.
- **More ways to rage quit.**
