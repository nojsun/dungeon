# Lineage Below: design

## Pitch

You do not play a hero, you play a family. Each life is a random villager of Glutbach with
German or Polish roots, random traits and stats. You make 2-5 option choices card by card.
When you die, one generation passes and you continue as an heir. The dungeon and the world keep
the marks your ancestors left.

## The loop

1. **Village**: market (buy, sell, smith), home and family, family chronicle, then descend.
2. **Dungeon**: rooms are cards (forks, doors, altars, chests, prisoners, shrines, resources,
   corpses, merchants...). Every 3-4 rooms there are stairs; every 4 depths a realm gate and its
   guardian.
3. **Leave any time**: climbing out costs half the food you have eaten so far this dive (the way
   up is known), one less with a rope and one less on a level of the family map. Each meal you
   are short costs 2 health unless you find something to eat (luck), but the climb never kills:
   at worst you crawl out with 1 health.
4. **Sell** the haul, upgrade gear, buy property, start a family.
5. **Death** (combat, starvation, spores, curse, old age) passes a generation.

## Survival

- **Hunger**: 10 points; -1 every 3 decisions (Glutton 2, Frugal 4). Foods restore different
  amounts (stale bread 2 ... travel ration 6). Starving costs health.
- **Aging**: 12 decisions = 1 year. Past 55, each year carries a growing chance of dying in bed.
- **Area items**: torches for the dark Drowned Vault and dark galleries (burn out after 6
  decisions), spore masks for the Glowcap Grotto (without one, spore rot grows in 3 stages
  and drains 1 health every 4, 3 or 2 decisions, like the cursed blade; a draught or shrine
  burns a stage out), rope for shafts, lockpicks for doors.

## Combat

Reigns-like: the foe shows a tell for its next attack, you pick Strike, Guard, Dodge, use an item
or Flee. Each attack kind (Heavy, Swift, Feint, Grab, Hex) has a best and worst answer. Each enemy
type has 3-5 attacks. Ten enemy types, including three realm guardians and the Hollowed: your own
ancestors.

## Realms

| Depth | Realm | Style | Needs | Guardian |
| --- | --- | --- | --- | --- |
| 1-4 | Ashen Crypts | brick vaults, pillars, torches | - | Crypt Warden |
| 5-8 | Glowcap Grotto | caves, stalactites, glowing fungi | spore mask | Spore Matriarch |
| 9-12 | Drowned Vault | flooded arches, darkness | torch | Drowned King |
| 13-16 | Rimefrost Halls | ice-block halls, icicles, crystal light | fur cloak (cold burns food) | Hoarfrost Queen |
| 17-20 | Molten Forge | black rock, lava channels and falls | cinder boots (floor burns) | Slag Colossus |
| 21+ | Sunken Temple | stepped pillars, vines, braziers | probing pole (dart traps) | Coiled God |

**Family map.** Each dive the hero pencils in the landmarks they pass (resources, shrines,
traders, libraries, gates). Climbing out alive inks the sketch into the family map; dying
leaves the notes on the body, where a descendant can recover them. The map lets a dive start
at its deepest inked level, makes known landmarks on a level three times as likely to be
found, and halves the Forge's and Temple's hazards on mapped levels. Open it with the Map
button or **N**.

Each deeper realm has its own regrowing resource room (frost lilies by a frozen delver,
obsidian on a lava river, jade idols in a trapped hall) and its own music.

Beating a guardian opens the next realm for the whole family; later heirs can take the family
route straight there.

## Party

Grown children (16+) can come along for free, but if they fall the family loses an heir.
Cousins, uncles, aunts, nephews and in-laws in the village (re-rolled each generation) ask a
wage at every descent; whoever you cannot pay stays home. Up to 3 companions. Each adds a blow
when you strike and may take a hit meant for you; at 0 health they die and enter the chronicle.
The deep realms are built for a party: the Rimefrost needs 1 companion, the Molten Forge 2 and
the Sunken Temple 3, and their enemies have 30% more health per realm past the Vault.

## The world evolves (the core)

Everything below is saved and changes between generations:

- **Resources** (fig tree, glowcap patch, silver vein, pearl bed, hive) deplete when harvested and
  regrow only after N generations. Rooms say which ancestor stripped them.
- **Ancestors return**: bodies left in the dungeon keep their gear. Left long enough in the
  Grotto, they become Sporebound and fight you, carrying their items. Bury them, take their
  keepsakes, or free them.
- **World events** roll between generations: drought (food dearer), bounty, rise of the empire
  (safer dungeon), warlord raids (more danger, businesses may burn), prospector rush, relic fever,
  spore bloom, guild tax, saints' wrath (after desecrating a shrine), smith guild.
- **Choices echo**: a freed prisoner opens a merchant stall in the village; a taken cursed blade
  is gone from the altar; a looted chest stays looted.
- **Family estate**: gold, the heirloom, a home (hut, cottage, manor) and businesses (bakery,
  apothecary, smithy, trading house, tavern) pass down. They pay yearly income and give perks:
  free rations and draughts per descent, cheaper smithing, better prices, extra health and stats.
- **Heirs**: marry (needs a home), have children (chance each year). Children start at 16 and you
  pick among them. With no children, a cousin, uncle, aunt, nephew or niece takes over at a random
  age, and half the savings go to lawyers.
- **Chronicle and family tree** record every life, cause of death and where each body lies.

## Sound

All audio is synthesised in code (no files): a tiny mixer of oscillators, plucks, bells and
filtered noise with one echo line.

- **Music** is generative and never loops: a breathing drone on root and fifth plus a wandering
  melody in a mode per place. Title (D dorian harp), village (G mixolydian lute), Ashen Crypts
  (E phrygian), Glowcap Grotto (F lydian), Drowned Vault (C aeolian, deep, water
  drips), combat (A harmonic minor, square bass and a kick). Moods crossfade.
- **Effects**: card turns, taps, hits, hurts, blocks, dodges, coins, eating, pickups, creaking
  doors, footsteps down stairs, spores, the smith's anvil, victory, a death toll and the
  generation bell. Most are inferred by watching the game state change, so rules code stays clean.
- The web build pulls samples through a ScriptProcessor at 22,050 Hz and suspends when the tab is
  hidden; native uses tinyaudio.

## Tech choices (performance first)

- macroquad without audio; one 0.8 MB WASM, no texture files.
- Procedural flat-shaded meshes, rebuilt only when the scene changes; one shader with 4 point
  lights, fog, and vertex-free dithering.
- The 3D view renders at ~160 px tall into an off-screen target with nearest filtering, so the
  pixel-art look is also the cheapest way to draw it. The canvas runs at CSS resolution.
- Game rules are plain data plus closures on cards, decoupled from rendering, so they are tested
  headless.

## Next ideas

- More realms and architecture styles (sunken temple, ice tombs).
- A visual family tree, more events and businesses.
