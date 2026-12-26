# Sound effects

Every sound the game plays, by file name. Drop a file here with that name
(any of .wav, .flac or .ogg; it is converted to .ogg and trimmed) and fill
in where it came from. A sound marked *shared* is used by more than one
effect, so one good file covers them all.

Licences: CC0 is easiest. CC-BY is fine, but list the author and link here
(the credits come from this file). Don't use CC-BY-NC (no commercial use),
in case the game is ever sold or goes in an app store.

Keep card sounds short (well under half a second), or they pile up during
auto-complete and fast deals. Effect sounds can be a few seconds long.

## Playing

| File | When | Looking for | Source / licence |
|---|---|---|---|
| `card-pickup` | picking up a card | soft card slide | |
| `card-place` | dropping a card on a valid spot | card snap or tap | |
| `card-invalid` | an illegal drop that slides back | soft thud or flick | |
| `card-flip` | a card turns face up | card flip | |
| `stock-draw` | drawing from the stock | quick flick | |
| `stock-recycle` | turning the waste back over | short riffle | |
| `foundation` | a card goes to a foundation | brighter tap or soft chime | |
| `suit-done` | a whole suit finished (Spider run, Klondike king) | little rising chime | |
| `undo` | undo | reverse whoosh or soft click | |
| `hint` | a hint is shown | gentle ping | |
| `stuck-yes` / `stuck-no` | "Am I stuck?" answers | sad trombone / encouraging ding | |

## Shared effects

| File | Used by | Looking for | Source / licence |
|---|---|---|---|
| `whoosh` | sweep, flip, kick, wind, cards flying off, dog | fast air whoosh | |
| `cards-scatter` | most rage quits, pickup deal, card house collapse | a deck of cards fluttering and landing | |
| `wood-crack` | punch, chop, stomp, kick, axe, wreck | table cracking or splitting | |
| `explosion` | nuke, misfire, cannon | cartoon boom | |
| `fire` | burn, misfire | crackling fire | |
| `wind-howl` | wind, both tornadoes | rushing wind | |
| `dog-bark` | dog rage quit, dog deal, dog victory lap | happy bark | |

## Rage quits

| File | Style | Looking for | Source / licence |
|---|---|---|---|
| `rage-windup` | every rage quit opens with a second of red screen and a table trembling up to a rattle | rising rumble, cards rattling, an angry growl | |
| `rage-punch` | fist hits the table, table cracks | heavy punch on wood, (wood-crack) | |
| `rage-sweep` | arm sweeps the table | (whoosh + cards-scatter) | |
| `rage-kick` | boot kicks from below | thump from underneath | |
| `rage-flip` | hands heave the table up and over | grunt and wooden scrape, then a crash | |
| `rage-chop` | karate chop, then the halves part | "hi-YAH" and a crack, then a split | |
| `rage-wind` | gust blows the cards away | (wind-howl) | |
| `rage-cat-land` | cat leaps onto the table | soft thump of paws landing, a chirpy meow | |
| `rage-cat-swat` | eight quick swats scatter the cards | paw swipe (plays eight times, so short) | |
| `rage-cat-strain` | the cat squats and strains | small grunt or straining meow | |
| `rage-cat-poop` | the deposit | wet plop | |
| `rage-cat-leave` | proud walk off | smug little meow or purr | |
| `rage-chainsaw-rev` | chainsaw revs (about half a second) | pull-start and rev | |
| `rage-chainsaw-cut` | cuts across the table | saw biting through wood | |
| `rage-nuke-drop` | the bomb falls (about half a second) | falling-bomb whistle | |
| `rage-nuke` | flash, shockwave, mushroom cloud | big rumbling boom | |
| `rage-axe` | six blows, faster and faster, the last one blasts everything | one axe chop into wood (plays six times) | |
| `rage-bullets` | sprays of bullet holes stitch across | machine-gun bursts, wood splintering | |
| `rage-tornado` | twister whirls the cards | (wind-howl), swirling | |
| `rage-blackhole` | opens, swallows everything, closes (about two seconds) | deep sci-fi drone with a suck and a final snap shut | |
| `rage-wreck` | one swing across the table | heavy chain creak and whoosh, crash on contact | |
| `rage-burn` | fire spreads, cards burn | (fire), whoomph of ignition | |
| `rage-stomp-fall` | the foot's shadow grows | descending whistle | |
| `rage-stomp` | the foot lands | huge stomp, ground shake | |
| `rage-dog-charge` | dog charges through the cards | galloping paws, (dog-bark) | |
| `rage-dog-sniff` | comes back and sniffs the table | dog sniffing | |
| `rage-dog-pee` | lifts its leg | trickle of liquid on wood | |
| `rage-dog-leave` | trots off | pattering paws, satisfied huff | |
| `rage-misfire-fuse` | fuse burns | fizzing fuse | |
| `rage-misfire-run` | the rocket skitters round the table | rocket screech, skittering | |
| `rage-misfire` | it goes off and sets off the others | string of firework bangs | |

## Deals

| File | Style | Looking for | Source / licence |
|---|---|---|---|
| `deal-shuffle` | every deal, before it starts | deck shuffle or riffle | |
| `deal-classic` | straight from the deck | (card-place per card) | |
| `deal-hands` | hands pitch each card | card flick | |
| `deal-ufo` | saucer beams each card down | UFO hum and tractor-beam zap | |
| `deal-pickup` | 52 cards in the air, all land in place | (cards-scatter) | |
| `deal-dog` | the dog brings each card | pattering paws, (dog-bark) | |
| `deal-magician` | wand taps, card appears in smoke | magic sparkle and poof | |
| `deal-cannon` | cannon fires each card | small cannon pop | |
| `deal-rain` | cards rain from a cloud | rain, thunder rumble | |
| `deal-tornado` | twister drops each card | (wind-howl) | |
| `deal-rake` | croupier's rake pushes each card | card sliding on felt | |
| `deal-pigeons` | pigeons fly each card in | wing flaps, coo | |
| `deal-shark` | ribbon spread, wave, spin into place | long card ribbon slide, flourish | |

## Win celebrations

| File | Style | Looking for | Source / licence |
|---|---|---|---|
| `win` | every win, as it starts | short fanfare | |
| `win-cascade` | cards bounce along the floor | bouncy boing or tap | |
| `win-fireworks-launch` | each rocket whistles up | rising whistle | |
| `win-fireworks-burst` | each bursts into stars | firework bang and crackle | |
| `win-fountain` | cards shoot up and rain down | water fountain whoosh | |
| `win-champagne-pop` | the cork shoots off | cork pop | |
| `win-champagne-fizz` | the foaming spray of cards | fizz and pour | |
| `win-dominoes` | each card topples into the next | one domino click (plays per card) | |
| `win-balloons` | cards float off on balloons | balloon inflate or squeak | |
| `win-doglap` | the dog's victory lap with a trophy | (dog-bark), happy panting, galloping paws | |
| `win-liftoff` | each of the four piles launches | rocket ignition and roar | |
| `win-disco` | mirror ball, dancing cards | short disco loop | |
| `win-cardhouse` | the house is built card by card, then collapses | (card-place) per card, then (cards-scatter) | |

## Trash can

| File | When | Looking for | Source / licence |
|---|---|---|---|
| `trash-in` | cards thrown into the can | metal can clatter | |
| `trash-shake` | can tipped up and shaken out | rattling metal can | |
