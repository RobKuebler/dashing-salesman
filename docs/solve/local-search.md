# The local search

We have a tour with some ugly places. Do not take the first best tour, improve it! The idea is to make a small change, check if the tour got shorter, and repeat this until no small change helps anymore. Then we have reached a **local optimum**.

The interesting question is what a *small change* should be.

## Two edges: untangle the tour

The smallest useful change is known as **2-opt**. Remove two edges, and the tour falls into two pieces. There is only one other way to connect them to a tour again:

```{image} ../_static/two-opt.svg
:alt: A tour that crosses itself. Taking out the two crossing edges and joining the ends the other way gives a shorter tour without a crossing
:width: 560px
```

This move can untangle a tour. Whenever a tour in the plane crosses itself, there is a 2-opt move that makes it shorter. You can [try it on its own](../guide.md#named-heuristics-swap-and-two_opt).

Sadly, 2-opt gets stuck early. A tour without crossings can still be quite bad, and many improvements need three or four edges **at the same time**.

## More edges: follow the chain

So let us exchange four edges. But which ones? With 10,000 cities, there are about 400 trillion ways to choose four edges of a tour. We cannot try them all.

The great idea of Lin and Kernighan is to not choose the edges independently, but to let **one lead to the next**. Think of it as rewiring:

1. Pick a city and cut one of its two edges. Now there is a loose end.
2. Connect the loose end to one of its candidates.
3. That candidate has three edges now, one too many. So cut one of its old edges. Now there is a new loose end.
4. Connect the loose end with the city from step 1, and we have a tour again. Or go back to step 2 and keep going.

Here is a real example with four edges. The square is where we started, and the circle is the loose end:

```{image} ../_static/move.svg
:alt: A move in five pictures. Four edges are taken out and four are put in, one after the other, and the tour ends 0.9 shorter
```

At each step, there are only a handful of options, because we only go to [candidates](edges.md#candidates). `solve` tries 8 candidates for the first new edge, 8 for the second one and 3 for the third. The fourth has no choice, since it has to go back to the start. In step 3, both old edges get a try.

### Never go into debt

There is one more trick that makes this fast. Think of a **bank account**: removing an edge earns you its length, and adding one costs you its length. In the example above, we start by earning 18.0, then pay 15.8 for the new edge and earn 21.6 for the next one, and so on.

The rule is: **the account must never drop to zero or below.** If the next edge is too expensive, do not take it, and do not go any further in this direction. Since the candidates are sorted by cost, we do not even have to look at the ones after it.

Is this not too strict? Maybe we have to go into debt first in order to win big later? Surprisingly, no! A move is a closed chain, so we may start it at any of its cities. And if the total is positive, there is always a starting point from which the account never goes into debt.

**Example:** the changes +1, −3, +5 add up to +3, but after two of them we are at −2. If we start with the last one instead, we get +5, +1, −3, and the account shows 5, 6, 3. No debts. Since `solve` tries all cities as starting points, this rule alone never makes us miss a move. (The limits of 8, 8 and 3 candidates do, but that is the price for being fast.)

**Note:** To keep it simple, we have used plain lengths here. For coordinates, `solve` counts with the [prices](edges.md#city-prices) on top. For a finished move, this makes no difference: each city loses as many edges as it gets, so all prices cancel out. But on the way, they influence which edge comes first and when the account is empty.

### Take the first one

As soon as a move makes the tour shorter, `solve` does it, and does not check whether there is a better one. This sounds impatient, but looking for the best move takes much longer, and the second one can still be done afterwards.

**Note:** Some chains do not give one tour, but several separate circles. We must not stop there, but we may continue, because the next exchange can merge the circles again.

## Only look where something happened

If you repair a house, you do not check all rooms again after replacing one light bulb. `solve` does the same with a **to-do list**. In the beginning, all cities are on it. We take one city off the list and try to improve the tour from there. If a move succeeds, the cities whose edges have changed go back on the list, because something new might be possible around them.

Once the list is empty, we are done. Watch it clean up the starting tour:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/local-search.jpg" src="../_static/local-search.mp4" aria-label="Animation: one move after the other removes the long edges of the starting tour"></video>
```

The list will become even more useful in the next step. If we change the tour at one place only, just a few cities are on the list. The repair is then very fast, no matter how many cities there are in total.

## Are we done?

In our example, the greedy tour was 14.4% longer than the best one, and now it is only 1.9%. Not bad!

But we are stuck. From here, every road to a better tour first leads through a worse one, or needs more than four edges at once. It is like standing on a small hill in the fog: every step leads down, although there is a much higher mountain nearby. We need something to push us off the hill. We need a [kick](kicks.md).
