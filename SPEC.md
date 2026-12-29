# Simulation rules

Both programs load the same galaxy file and must produce **the same history, bit for bit**. This file
is the referee: if the two disagree, whichever one breaks these rules is wrong.

All state is integers. Division truncates toward zero. Nothing depends on thread timing: parallel
steps only change their own planet or ship, and everything that crosses planets happens in order.

## Dice

`mix(x)` is SplitMix64: `z = x + 0x9E3779B97F4A7C15`, `z = (z ^ z>>30) * 0xBF58476D1CE4E5B9`,
`z = (z ^ z>>27) * 0x94D049BB133111EB`, `z ^ z>>31`, all wrapping. A person's or ship's roll for a
turn is `mix(turn_key ^ id)`, so it doesn't matter who is processed first.

- `year_key = mix(seed ^ mix(year))`, with years counted from 1
- `month_key = mix(year_key + month)`, with months 0 to 11

## Goods

| # | Good | Base price | Wanted stock |
|---|---|---|---|
| 0 | Food | 100 | 10 x people + 100 |
| 1 | Ore | 150 | 2 x people + 100 |
| 2 | Fuel | 200 | 2 x people + 100 |
| 3 | Goods | 400 | 2 x people + 100 |

`price = max(base / 8, 4 * base * wanted / (3 * max(stock, 0) + wanted))`. 100 price units are 1 credit.

## Year, part 1: people (parallel over planets)

First every planet gets an **appeal** from its state at the start of the year:
`clamp(stock[food] * 10 / (people + 1), 0, 200) + clamp((capacity - people) * 100 / capacity, -100, 100)`,
minus 50 if its owner is at war.

Its **best job** is the good with the highest `price * richness` (first wins a tie). Then each person, in
order, with `r = mix(year_key ^ id)` and ten-bit rolls `r0 = r & 1023`, `r1 = r>>10 & 1023`, ... `r5`:

1. Age by 1 (stops at 250).
2. Eat 10 food (6 under age 14). Fed: health +10 (max 100), mood +2 (max 100). Not enough left: health
   and mood -30 (min 0).
3. Burn 1 fuel. If there is none: health and mood -5 (min 0). If the planet's owner is at war: mood -2 (min 0).
4. Ages 16 to 69 work: `out = richness[job] * (500 + skill) * health / 40000`, added to the planet's
   production. `pay = out * price[job] / 100`, of which `pay * tax / 100` goes to the planet's revenue and the rest
   to wealth. If `r0 < 200`, skill +5 (max 1000).
   If `r1 < 100`, switch to the best job.
5. Pay for food: `wealth -= need * price[food] / 100`. Clamp wealth to 0..=1000000.
6. If 2 goods cost (`2 * price[goods] / 100`) less than a quarter of wealth and 2 are in stock: buy
   them, mood +5 (max 100). Otherwise mood -3 (min 0).
7. Die if health is 0 or `r3 < risk`: 2 below age 60, otherwise `4 + (age - 60)^2 / 4`.
8. Ages 20 to 40 with health above 50 have a child if `r4 < clamp(150 * (capacity - people) / capacity, 10, 150)`,
   using the head count at the start of the year. Child: `id = mix(id ^ year_key ^ 0xC41D)`, age 0,
   best job, skill `100 + r5 % 400`, health 80, mood 60, wealth 0.
9. From age 16, move if `mood < 30 && r2 < 150`, or `r2 < 3`: look at three planets. For k = 0, 1, 2,
   `q = mix(r + k)`; star = own star if `q % (lanes + 1) == 0`, else the neighbour on lane `q % (lanes + 1) - 1`;
   planet = `(q >> 32) % planets there` (skip stars with none). Go to the one with the highest appeal
   (first wins a tie) if it beats the current planet's. Movers lose half their wealth and get mood 50.

Children join the end of the list. Production of goods is capped at `2 * stock[ore]` and uses up half its
amount in ore. Stock then loses an eighth, and this year's production is added.

If a state rules the planet, `unrest = clamp(unrest + (45 - mood) / 5 + (tax - 10) / 5, 0, 100)`, where `mood` is the
total mood of those who stayed (children not counted) divided by their number plus 1.

Finally, movers join their new planets, in order of the planet they left.

## Year, part 2: trade (12 months)

**A. Every ship acts (parallel).** `r = mix(month_key ^ id)`.

- *Docked and resting:* rest one month less.
- *Docked:* look for the best trade within 6 months by shortest route (ties: lower star number). For each
  good, `load = min(200, stock / 2, cash * 100 / price)`, ignored under 10. For each planet other than this one,
  in the order the search reaches it, unless its owner is the enemy of this planet's owner, `score = (price there - price here) * load * (768 + (mix(id ^ planet) & 511)) / (months + 2)`.
  The highest positive score wins (first wins a tie). With no trade, fly on
  empty: `lane = r % lanes` of this star, planet = `(r >> 32) % planets there`. If that star has none, rest 3 months.
- *Flying:* one month less to the next star. On reaching it, pirates strike if `r & 1023 < danger`
  and take half the cargo, rounded up. Then fly on, or arrive.

A trip within one star system takes 1 month and meets no pirates.

**B. Deals (in ship order).** Loading ships buy `min(load, stock / 2)`, or rest 1 month if that is under 10.
Arrived ships sell everything at the planet's price and dock. If a state rules the
planet, a twentieth of the price is duty and goes to its revenue. Every ship then pays 5 upkeep, and
cash never drops below 500.

**C. Prices update (parallel).**

## Year, part 3: states

**A. Census.** Every state collects its planets' revenue and lists its planets. A state without planets is gone:
its war ends, and its slot is free. A state that lost its capital picks its most populous planet (first wins a tie).

**B. Plans (parallel).** Each state looks at the planets around its own stars and one lane away, in the order of its
planet list, own star first. `value = people + 2 * total richness`. It picks the most valuable free planet, and the
foreign planet with the highest `value * 1000 / (owner's fleet in the census + 100)`. An attacker only looks at its enemy's planets.
First wins a tie.

**C. Actions (in state order).** `r = mix(year_key ^ id)`.

1. *Budget:* the fleet loses a tenth. With n planets, pay `n * (200 + 4n)`. If that can't be paid, the treasury is 0, the
   fleet loses another quarter and tax goes up 2 (max 40). Otherwise tax goes down 1 (min 5). Then spend an eighth of the treasury
   on the fleet, or half at war: 10 credits for 1 strength.
2. *Settle:* take every free planet at the chosen free planet's star, 500 each, while there is money. Unrest starts at 20.
3. *Declare war* on the owner of the chosen foreign planet if neither is at war, `r & 1023 < 250`, and
   `2 * fleet > 3 * enemy fleet`.
4. *Attack,* if it started its war before this year: `mine = fleet * (768 + (r>>10 & 511)) / 1024`,
   `theirs = enemy fleet * (768 + (r>>20 & 511)) / 1024`. If `mine > theirs`, the attacker loses an eighth and the enemy a
   quarter, and all enemy planets at the target's star change hands, with unrest 60 and half their stock gone. Otherwise the attacker loses a
   quarter and the enemy an eighth. Peace comes if there was no target, after `5 + (r>>30) % 8` years, or
   if `2 * mine < theirs`.

**D. Rebellion (in planet order).** A planet with unrest 100, other than a capital, breaks free with unrest 0.
`id = mix(year_key ^ mix(planet))`. If `id & 7 == 0` it founds a new state, in the first slot that was free in the census or else a new
one, with a fleet of `100 + old fleet / 4`. The old state's planets at the same star and one lane away join it if their
unrest is 30 or more, except the capital.

**E. News (parallel).** Every planet learns its owner's tax and enemy.

## Start

Stock is the wanted stock of each good. Person `i` of planet `p` has `id = mix(seed ^ mix(p << 32 | i))`,
age `id % 70`, job `(id >> 8) % 4`, skill `100 + (id >> 16) % 500`, wealth `(id >> 32) % 200`, health 80, mood 60.
Ship `i` has `id = mix(~seed ^ mix(i))`, 5000 cash, and starts docked at planet `id % planets`.

State `i` has `id = mix(seed ^ mix(0x57A7E << 32 | i))`. Its capital is planet `id % planets`, or the next free one, and it also rules
every free planet at that star. A new state has 1000 in its treasury, 10% tax and a fleet of 100.

## Fingerprint

`h = mix(h ^ value)` over the entire state: every planet's stock and prices, every person, every ship and
every state.

## Galaxy file

Text. Every star has at least one lane. Only the numbers count, in this order: version, seed; stars, then `x y danger`; lanes, then
`star star months`; planets, then `star capacity people` and the four richness values; ships; states.
