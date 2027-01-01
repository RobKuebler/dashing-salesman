# How `solve` works

Imagine that you have to visit 2,000 cities and want to drive as little as possible. You give the list to `solve`, wait ten seconds, and get a tour that is very close to the best one. How does it do that? It cannot just try all tours: already for 20 cities, there are 60 quadrillion of them.

On this page, I will show you everything that happens in these ten seconds, from the first step to the last. You can read it from top to bottom. You should know what a graph is, but you do not need to know anything about the traveling salesman problem.

## The plan

There are seven steps:

```{image} ../_static/flow.svg
:alt: Seven steps follow each other. On one core: renumber the cities, prices, candidates, greedy tour and local search. On all cores: many more tours made the same way, combine them, and kick the best one until the time is up
```

Here they are in one sentence each:

1. **Renumber the cities**, so that the computer finds its data faster.
2. **Give each city a price.** The prices tell us which edges are likely to be part of a good tour.
3. **Pick 8 candidates per city.** From now on, we only look at these few promising edges and ignore nearly all others.
4. **Build a tour and repair it**, until no small change makes it shorter.
5. **Make many more tours** in the same way, each of them a bit different.
6. **Combine the tours**, such that the good parts of all of them end up in one.
7. **Kick the best one:** break a small part of it, repair it, and keep the result if we like it. Repeat this until the time is up.

An *edge* is the direct way between two cities. A *tour* visits every city once and returns to the start, so with 2,000 cities, it consists of 2,000 edges.

Steps 1 to 3 do not touch any tour. They are preparation: they make the later steps faster and smarter. Steps 4 to 7 do the actual work. Step 4 gets stuck at some point, and the other three are there to get further anyway.

### The example that we follow

To see what each step is good for, we will follow one real run: 2,000 random cities in a square, ten seconds, four cores. You can create the same cities yourself:

```python
import numpy as np
import dashing_salesman as ds

xy = 1000 * np.random.default_rng(0).random((2000, 2))
trip = ds.Instance.from_coordinates(xy).solve(time_budget=10)
```

I have printed the length of the tour after each step. The final tour had length 32,228, and when I say that a tour is *1% too long*, I mean compared to this one.

> Note: This page is about round trips through points on a map. Paths, matrices and one-way streets go through the same steps with a few changes, which you can find in [Other inputs and speed](variants.md).

## Step 1: Renumber the cities

Let us start with an easy one that has nothing to do with tours.

Your processor is fast, but your memory is slow. That is why the processor always loads a bit more than you asked for, hoping that you need it soon. So it pays off if things that are used together are also **stored together**.

The later steps jump from a city to its neighbours on the map all the time. If the neighbours of city 17 have the numbers 1,711 and 938, their data is far away in memory, and the processor has to wait. It would be much better if they had the numbers 16 and 18.

So `solve` draws a line through the map that passes all cities, and numbers them in this order. The line is a **Hilbert curve**. It visits one quarter of the map completely before it goes to the next one, and does the same within each quarter, and so on. So cities with similar numbers are close together on the map:

```{image} ../_static/hilbert.svg
:alt: Going through 400 cities by number jumps all over the map. After renumbering along a Hilbert curve, each step is short
:width: 620px
```

The line on the right is not meant to be a good tour. It only gives the cities new names, and in the end, `solve` translates them back. In an early test version, this gave about 40% more kicks in step 7. Not bad for giving things a new name!

## Step 2: Give each city a price

With 2,000 cities, there are about 2 million edges, and a tour needs only 2,000 of them. Most of the others are obviously silly: nobody drives from Hamburg directly to Munich if there are hundreds of cities in between. So before we build a tour, we want to know:

> Which edges are likely to be part of a good tour?

This step and the next one answer this question. The trick is to first solve an easier problem that looks similar.

### A tree is almost a tour

Finding the shortest tour is hard. Finding the cheapest **spanning tree** is easy. A spanning tree is a set of edges that connects all cities without any circle. To get the cheapest one, go through all edges from short to long and take each one, unless it closes a circle. That's it already.

The two are close relatives: remove one edge from a tour, and what is left connects all cities and has no circle. So it is a spanning tree, just one without any branches. Maybe the edges of the cheapest tree are good for a tour as well?

Kind of. The problem is that in a tour, every city has **exactly two edges**. A tree does not care about this. It has dead ends with only one edge, and junctions with three or more.

So let us push the tree until it looks more like a tour.

### A tiny example

Here are four cities. H is the hub in the middle:

```{image} ../_static/price-example.svg
:alt: Four cities A, B, C and a hub H. Without prices, the cheapest tree connects A, B and C to H. If each edge at H costs 1 more, the cheapest tree is the path A, B, H, C. Together with the edge from A to C, this is the best tour
```

On the left, you can see the cheapest tree. It is a star: H is close to everybody, so everybody is connected to H. This gives H three edges, which is one too many for a tour.

Now H gets greedy and charges a **fee of 1 for each edge** that touches it. In the middle, you can see the new costs: the edge from A to H used to cost 2.6, and now it costs 3.6. Suddenly, it is cheaper to connect A to B for 2.9, and the tree changes. The junction is gone! On the right, we add the edge from A to C, and we have the best tour.

This fee is the **price** of a city.

### Why are we allowed to do this?

Wait, are we not cheating? We have just changed what the edges cost. Maybe we have also changed which tour is the best? Let us check. With four cities, there are only three different tours:

| Tour | Real length | With a price of 1 for H |
|---|---|---|
| A–B–H–C–A | **11.1** | **13.1** |
| A–B–C–H–A | 11.3 | 13.3 |
| A–C–B–H–A | 12.2 | 14.2 |

Every tour got more expensive by exactly 2. This is no coincidence: every tour enters H once and leaves H once, so it uses two edges there and pays the fee twice. Hence, the best tour is still the best.

A *tree*, on the other hand, may have one edge at H or three, so it pays the fee once or three times. This is the whole trick:

> Prices change which tree is the cheapest, but not which tour is the shortest.

So we may choose the prices as we like. Let us choose them such that the cheapest tree looks as much like a tour as possible.

### How do we find good prices?

By trial and error! Start with a price of 0 for each city, and then repeat:

1. Build the cheapest tree with the current prices.
2. If a city has **three or more edges**, it is too popular. Raise its price.
3. If a city has **only one edge**, it is not popular enough. Lower its price, even below zero. A negative price is a discount: "Connect to me once more, and I will pay you!"
4. If a city has two edges, all is well. Leave its price alone.

How much do the prices move? In the first round, one average edge of the tree for each edge too many or missing. So if a city has four edges, two too many, its price goes up by two average edges. Then the steps shrink from round to round, until they are only 1% of the first one.

This is just supply and demand. Watch how the colored cities, which do not have two edges, slowly disappear:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/prices.jpg" src="../_static/prices.mp4" aria-label="Animation: with each round the spanning tree gets fewer dead ends and junctions"></video>
```

It gets worse at first, because the first steps are so large. A city that was too popular is suddenly so expensive that everybody avoids it, and its neighbours get overrun instead. But the smaller the steps get, the more things settle down. (To swing back and forth less, `solve` also looks a bit at the tree of the round before: it takes 70% of the current number of edges plus 30% of the previous one.)

There are up to 100 rounds, but they may take at most a fifth of the time budget. In each round, `solve` has to build a tree. To make this fast, it only uses a few edges: those from each city to the 3 nearest ones in each of the four directions (up right, up left, down left, down right).

### Which prices are the best?

Each round has its own prices. Which ones should we keep? We could count how many cities have two edges, but there is something better. For each round, `solve` computes a score:

> score = cost of the cheapest tree with prices − 2 · (sum of all prices)

Why subtract this? We have just seen that every tour pays each price exactly twice. So if we took a tour instead of the tree, the subtraction would give us back its real length. The score is the same calculation for the tree: what it costs once we take out what a tour would have paid in fees.

Let us compute it for the four cities. Without prices, the star costs 1.6 + 2.2 + 2.6 = 6.4, and there is nothing to subtract, so the score is 6.4. With a price of 1 for H, the new tree costs 2.9 + 2.6 + 3.2 = 8.7. We subtract 2 · 1 and get a score of 6.7. It went up, and the tree got better!

This is no accident. Remember that a tour without one of its edges is a spanning tree. The *cheapest* spanning tree costs at most that, so it is normally cheaper than the best tour. There are two reasons for this. First, it has one edge less. We cannot change that, but with many cities, one edge hardly matters. (With four cities, it does: that is why 6.7 is still far away from the best tour with 11.1.) Second, it may use junctions and dead ends, which a tour may not. So the score normally stays **below** the length of the best tour. And the closer it comes, the less the tree saves with its junctions and dead ends, i.e., the more it looks like a tour. That is why `solve` keeps the prices with the **highest score**.

For the 120 cities from the animation, it looks like this:

```{image} ../_static/score.svg
:alt: The score starts at 731, drops to 468, and then rises to 803. The best tour has length 816, and the score always stays below it
:width: 620px
```

And this is what we get for it. The tree on the right is not a tour, but 90% of its cities have two edges:

```{image} ../_static/trees.svg
:alt: The spanning tree without prices has many dead ends and junctions. With prices, few of them are left
```

> Note: If you know Lagrange multipliers, you have probably recognized them. We drop the condition "every city has two edges" and put it into the costs instead, and the loop above is subgradient ascent. The idea comes from [Held and Karp](https://doi.org/10.1287/opre.18.6.1138). I wrote that the score *normally* stays below the best tour, because there are exceptions. `solve` builds its trees from a few edges only, and with all edges, there could be a cheaper one. Also, with many discounts, edges can cost less than zero, and then having one edge less is no advantage for the tree anymore. This does no harm, as we only need good prices here. With a bit more care, the score becomes a *proof* that no tour can be shorter than a certain length. You can read about it in [How good is a tour?](lower-bound.md)

In our run with 2,000 cities, all of this took less than 0.1 seconds.

## Step 3: Pick candidates

Now we can answer our question. Each city gets a list of 8 other cities, its **candidates**. When a later step looks for a new edge from a city, it only tries those to its candidates. Instead of 1,999 options per city, we only have 8, and that makes everything after this step much faster.

But we have to choose well, because edges outside of these lists are hardly ever tried.

### Why not just the nearest ones?

Taking the 8 nearest cities is the obvious idea, and it works well if the cities are spread evenly. But look at the large dot on the left:

```{image} ../_static/candidates.svg
:alt: A city next to a dense cluster. Its 8 nearest cities all lie in the cluster. The 8 candidates also lead away from it
```

It lives at the edge of a cluster, and all of its 8 nearest neighbours are in there. We would never try to leave the cluster from here, although somebody has to! The list on the right is better, as it also contains ways out. It consists of two parts.

### Five candidates from the tree

Take the tree with the best prices from step 2. Its edges are probably good. But what about an edge that is not in the tree? We can ask: **how much more would the tree cost if we forced this edge into it?**

This is easy to compute. Adding an edge to a tree closes a circle. To get a tree again, we have to remove another edge of this circle, and of course, we remove the most expensive one:

```{image} ../_static/alpha.svg
:alt: A tree with a new edge of length 2.1. It closes a circle, from which an edge of length 1.8 can be removed, so alpha is 0.3
:width: 520px
```

Here, the new edge costs 2.1, and we can remove one that costs 1.8. So the tree gets more expensive by 0.3. This number is called **alpha**. The edges of the tree itself have an alpha of 0. If alpha is small, the edge *almost* made it into the tree.

Why is this better than the length? Because alpha does not ask "Is this edge short?", but "Is this edge short, given what else is around?" An edge of 50 km is terrible within a city, but great if it is the only way out of a valley.

So each city gets the 5 others with the smallest alpha, among the edges that were used for building the trees. All costs are with prices here. The idea of using alpha comes from [Keld Helsgaun](https://doi.org/10.1016/S0377-2217(99)00284-2), the author of the famous solver LKH.

### Three candidates by direction

The other 3 places are an insurance, in case the tree got something wrong. We look at the two nearest cities in each of the four directions, and take the closest ones that are not on the list yet ("by quadrant" in the picture). This way, a city rarely knows only neighbours on one side.

> Note: Why 5 and 3, and not 6 and 4? Numbers like these, here and in the later steps, come from experiments. There is no theory behind them.

That was the preparation. Now we can build a tour!

## Step 4: Build a tour and repair it

### The greedy tour

We have good edges, so let us just take the best ones. Go through all edges between a city and its candidates from cheap to expensive (with prices), and take each edge that still fits. An edge does not fit if

- one of its two cities has two edges already, or
- it closes a circle that does not contain all cities.

It looks like this:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/start.jpg" src="../_static/start.mp4" aria-label="Animation: short pieces appear all over the map and grow together, until a few long edges close the tour"></video>
```

It starts well and ends badly, as greedy algorithms like to do. In the beginning, there are plenty of short edges. In the end, some loose ends are left all over the map, and none of the candidate edges fits anymore. Then `solve` takes other edges as well, again from short to long, until the tour is closed. Those are the long edges that you see at the end.

**In our run**, the greedy tour had length 36,302, so it was 12.6% too long. It took a few milliseconds.

That is not good yet, but the tour is great in most places and horrible in a few. And horrible places are easy to find and to repair.

### The simplest repair: two edges

The idea is to make a small change, check if the tour got shorter, and repeat this until no small change helps anymore. This is called a **local search**.

The smallest useful change is known as **2-opt**: remove two edges, and the tour falls into two pieces. There is only one other way to connect them to a tour again:

```{image} ../_static/two-opt.svg
:alt: A tour that crosses itself. Taking out the two crossing edges and joining the ends the other way gives a shorter tour without a crossing
:width: 560px
```

This removes crossings, for example. But it gets stuck early, because many improvements need three or four new edges **at the same time**.

### Up to four edges: follow the chain

So let us exchange up to four edges. But which ones? With 2,000 cities, there are about 665 billion ways to choose four edges of a tour. We cannot try them all.

The great idea of [Lin and Kernighan](https://doi.org/10.1287/opre.21.2.498) is to not choose the edges independently, but to let **one lead to the next**:

1. Pick a city and remove one of its two edges. The city at the other end of this edge is now a **loose end**: it has only one edge left.
2. Connect the loose end to one of its candidates.
3. This candidate has three edges now, one too many. So remove one of its two old edges. The city at the other end of *that* edge is the new loose end.
4. Now there are two options. Either connect the loose end to the city from step 1, and every city has two edges again. Or go back to 2 and continue, until four edges are removed.

Here is a real example with four edges. The square is the city where we started, and the circle is the loose end:

```{image} ../_static/move.svg
:alt: A move in five pictures. Four edges are taken out and four are put in, one after the other, and the tour ends 1.7 shorter
```

Let us follow the numbers in the picture. We remove an edge of length 20.0, so we have gained 20.0. Then we add one of length 13.7 and remove one of length 12.9, which leaves a gain of 20.0 − 13.7 + 12.9 = 19.2. We do this two more times. In the end, we close the tour with an edge of length 14.0, and the tour is 1.7 shorter than before.

How many chains are there? `solve` tries 8 candidates for the first new edge, 8 for the second and 3 for the third. The fourth new edge has no choice, as it has to lead back to the start. And in 1 and 3, it tries both old edges of the city. So for each starting city, that makes at most 2 · (8 · 2) · (8 · 2) · (3 · 2) = 3,072 chains with four edges. For all 2,000 cities together, these are about 6 million instead of 665 billion. And most of them are never looked at, because of the next trick.

Two details for the curious:

- Closing a chain does not always give a tour. Sometimes, every city has two edges, but we get several separate circles. Then `solve` does not add the closing edge, but goes on from the loose end, because the next exchange may connect the circles again. In the picture, this is the case after ②: if we connected the loose end to the square there, the piece between the two would be a circle of its own.
- As soon as a chain makes the tour shorter, `solve` carries it out. It does not check if there is an even better one.

### Never go into debt

Think of the gain as a **bank account**. Removing an edge earns you its length, and adding one costs you its length. In the example, the account showed 20.0, then 6.3 after paying for the first new edge, then 19.2, and so on.

The rule is: **the account must never drop to zero or below.** If the next edge is too expensive, do not take it. The candidates are sorted from cheap to expensive, so we can skip all that come after it, too. This removes most of the chains right away.

Is this not too strict? Maybe we have to go into debt first in order to win big later? Surprisingly, no!

We only care about chains that make the tour shorter, so those with a positive total. And a finished chain is a closed loop: remove, add, remove, add, and back to the start. So we can begin it at different cities, and it is still the same exchange. For example, combine each removed edge with the new edge after it into one number, and assume that we get the changes +1, −3 and +5. In total, this is a gain of 3. But if we start with the +1, the account shows 1, −2, 3, so we would give up after the second change. Let us start with the +5 instead, and it shows 5, 6, 3. No debts!

```{image} ../_static/account.svg
:alt: The account for the changes +1, −3, +5, two times around. Started at the first change, the account shows 1, −2 and 3. Started at the lowest point, it shows 5, 6 and 3
```

This always works: **start right after the lowest point of the account** (the last one, if there are several). In the picture, we go through the three changes two times, and the lowest point is the −2. Why can the account never fall below this point afterwards?

- Until the end of the first round, this is clear: −2 was the lowest point of this round.
- In the second round, we do the same changes again, but we begin with the 3 that we have gained in the first round. So everything is higher by 3 than it was before, and hence above −2 as well.

So if we begin to count after the lowest point, we are always above zero. Since `solve` tries every city as a starting point, it also gets to the right one. So the rule costs us nothing, as long as the new edges are among the candidates that we try.

> Note: I have used plain lengths here. `solve` uses the costs with prices. For a finished exchange, this makes no difference: every city loses as many edges as it gets, so all prices cancel out. They only influence which edges are tried first, and when the account is empty.

### Only look where something happened

If you repair one room of a house, you do not check all the others again. `solve` does the same with a **to-do list**. In the beginning, all cities are on it. It takes one city off the list and tries the chains that start there. If one of them helps, all cities whose edges have changed go back on the list, because something new might be possible there. Once the list is empty, we are done:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/local-search.jpg" src="../_static/local-search.mp4" aria-label="Animation: one move after the other removes the long edges of the starting tour"></video>
```

**In our run**, the tour now had length 32,611. It went from 12.6% too long to 1.2%, in about two milliseconds. Nice!

But now we are stuck. There are better tours, but no single chain of up to four edges gets us there. This is called a **local optimum**, and the remaining three steps are all about getting out of it.

## Step 5: Make many more tours

One tour is stuck with its mistakes. But another tour would be stuck with *different* mistakes! So if we had many tours, we could take the good parts from each of them. This is what step 6 does. First, we need the tours.

We cannot just repeat step 4, though. It would give us the same greedy tour every time. So `solve` **lies about the distances**: for each new tour, it adds a random amount between 0 and 40% of its length to the cost of every candidate edge. Only then it sorts the edges and builds the greedy tour.

A short edge still comes before a much longer one, but edges with similar lengths change places. So we get a different tour each time, and each one is still decent. The lie only matters for the order in which the greedy tour takes its edges. The local search that comes afterwards does not know about it and works exactly as in step 4.

`solve` makes up to 300 tours in total, but this may take at most a third of the time that is left after step 4. From here on, all cores are busy: each one builds its own tours.

**In our run**, there was enough time for all 300 tours. It took a quarter of a second. On average, they were 2.0% too long, and the best one was still 1.2% too long. So just making many tours and taking the best one gets us nowhere. We have to combine them.

## Step 6: Combine the tours

This step is called **edge assembly crossover**, or EAX for short. It was invented by [Nagata and Kobayashi](https://doi.org/10.1287/ijoc.1120.0506), and it is one of the best ideas for the traveling salesman problem that anybody has had so far.

### Two tours know more than one

Take two of our 300 tours and put them on top of each other. In most places, they agree. In a few places, they differ.

If both tours use an edge, it is probably a good one. We can check this. For five maps with 100 random cities each, we computed the best tour with a proof, and compared it to pairs of tours after the local search. (This was a test with a small Python model, and the tours started from random orders instead of greedy tours.)

| | Share of the edges of a tour | How many of them are in the best tour |
|---|---|---|
| Edges that both tours have | 82 to 87% | **90 to 97%** |
| Edges that only one of them has | 13 to 18% | 46 to 48% |

So if the two agree, they are nearly always right. If they do not, it is like flipping a coin. This tells us what to do: **keep the common edges, and only play with the differences.**

### Take the best of both

Here are two tours through eight cities. Let us call them the **parents**. Both have made one mistake, but at different places:

```{image} ../_static/best-of-both.svg
:alt: Two tours through the cities A to H, both of length 25.2. The first crosses itself on the left, the second on the right. Their differences form two separate loops. Swapping the left loop in parent 1 gives the best tour, of length 21.6. Swapping the right loop gives a tour with both mistakes, of length 28.8
```

In the third picture, the edges that both have are gray. The others form **two separate loops**, one on the left and one on the right. Each loop is a question of its own: "Shall we do it like parent 1 here, or like parent 2?"

So let us start with parent 1 and **swap a loop**, which means: remove its blue edges and add its orange ones. (Careful, in this step, the colors stand for the two parents: blue is parent 1, and orange is parent 2.) If we swap the left loop, we repair the mistake, and the **child** is shorter than both of its parents. If we swap the right loop, we copy the mistake of parent 2. Bad idea, so we throw this child away.

This is the whole trick. But what exactly is a loop, and how do we find one if there are thousands of cities?

### How to find the loops

By walking along the edges that only one of the parents has:

1. Start at a city where the parents differ, and leave it over a **blue** edge, i.e., one that only parent 1 has.
2. Continue over an **orange** edge, i.e., one that only parent 2 has.
3. Then blue again, then orange, and so on. If there are two edges to choose from, flip a coin.
4. If you come back to a city where you have been before, you have closed a circle. Compare its first edge and its last edge, which meet in this city. If one is blue and the other one orange, the colors take turns all the way around, and you have found a loop. Put its edges aside. If both have the same color, just walk on. (If you have been in this city several times, check this for each of the earlier visits.)
5. After a loop, go on from the city where you have closed it. If there are no edges left at this city, start again somewhere else, until all edges are used up.

In the picture, the left loop is E–G (blue), G–H (orange), H–F (blue), F–E (orange).

Can we get stuck on the way? No! Every city has two edges in each of the tours. If we ignore the common ones, it has as many blue edges left as orange ones. So whenever we arrive over a blue edge, there is an orange one to leave, and the other way around.

And why do the colors have to take turns? Because then each city of the loop loses a blue edge and gets an orange one. So after swapping the loop, **every city still has exactly two edges**. If we just mixed the edges of both parents at random, some cities would end up with one edge and others with three.

### How to join the circles

Two edges at each city are necessary for a tour, but they are not enough. After swapping a loop, we may have several separate circles instead of one tour.

No problem, we just join them. Take the smallest circle. Remove one edge from it and one edge from another circle, and connect the four loose ends such that the two circles become one. There are many ways to do this, so `solve` takes the cheapest one, where one of the two new edges has to lead to a candidate. Repeat this until only one circle is left: our child.

You can see everything in slow motion here. First the walk, then the swap, and then two circles are joined:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/birth.jpg" src="../_static/birth.mp4" aria-label="Animation: two tours through 60 cities are put on top of each other. A walk that takes turns between blue and orange edges finds a loop. Swapping it leaves two circles, which are joined with two new edges. The child is shorter than both parents"></video>
```

### From 2 tours to 300

Two parents are not enough, because their child can only be as good as what the two know. So let us use all 300 tours:

1. Put all tours in a circle in random order. Each one forms a pair with the next one.
2. Each pair makes children. If there is one that is shorter than the *first* parent, it takes the place of the first parent.
3. Repeat this with a new random order.

One such round is called a **generation**. Why does the child replace the first parent, and not simply the worse one? Because the child is nearly the same tour as the first parent, just with a few edges from the second one. If it replaced the second one, we would have nearly the same tour twice, and lose everything that only the second one knew.

Here are 30 tours through 200 cities, all drawn on top of each other. Blue edges are in all tours, orange ones only in some of them:

```{raw} html
<video class="wide" controls loop muted playsinline preload="metadata" poster="../_static/population.jpg" src="../_static/population.mp4" aria-label="Animation: thirty tours on top of each other. At first, most edges are orange, so only some of the tours have them. From generation to generation, more of them turn blue, and the average and the best tour get shorter"></video>
```

In the beginning, it is a mess. Then the good edges spread, the bad ones die out, and the tours agree on more and more of the map. If this reminds you of evolution, you are right: methods like this are called **genetic algorithms**.

### First fast, then careful

Which loops should a pair swap? There are fast and careful ways to do this, and `solve` goes from one to the other. It moves on whenever the current way does not help enough anymore.

**All good loops at once.** Look at each loop alone: does it make the tour shorter if we ignore the separate circles for a moment? Swap all loops for which the answer is yes, and then join the circles once. Each pair has only one child, so a generation is fast, and the tours improve quickly. This goes on until a generation gains less than a quarter of what the first one did.

**One good loop after the other.** Now `solve` swaps a single loop, joins the circles, keeps the result if it is shorter, and continues with the next loop. This takes longer, but finds more, because now we know for each loop what joining its circles costs. It ends once a generation gains nothing anymore.

**Single loops with variety.** Now each pair gets up to 30 children, each with one other loop swapped, and only one of them can win. You might think that this should be the shortest one. But then one lucky tour would quickly spread its edges everywhere, also its bad ones. Soon, all tours would be the same, and there would be nothing left to combine.

So `solve` also looks at what we lose. Imagine two children:

- Child 1 is 5 km shorter than its parent, but it removes an edge that *no other tour* has. This edge would be gone forever.
- Child 2 is only 4 km shorter, but it removes an edge that half of the tours have. Nobody will miss it.

Then `solve` may well prefer child 2. It takes the child with the largest gain *per lost variety*. If a child does not cost any variety at all, it beats all that do. (Variety is measured as entropy: sum up −*p* · log *p* over all edges, where *p* is the share of the tours that have the edge. If all tours are the same, each *p* is 0 or 1, and the sum is 0.)

**Blocks of loops.** Until now, each loop had to help on its own. But sometimes, a loop makes the tour longer, and only together with a second one, it makes it shorter. So in the end, a child gets a whole **block** of loops that touch each other. You can imagine this as taking over a connected region from parent 2.

But not every block is a good one, because we do not want to end up with lots of separate circles. Look at the border of the region, i.e., the cities that have one edge from parent 1 and one from parent 2. (What about the edges that both parents have? They form pieces that lie between two loops. `solve` counts each piece as a part of one of these two loops. So it belongs to parent 2 if this loop is in the block, and to parent 1 otherwise.) Can there be a separate circle that never crosses the border? No! It would consist of edges of a single parent. But a parent is one large tour, so it does not contain any smaller circle. Hence, each separate circle has to cross the border, and at least two times, because it has to come back. So **few border cities mean few circles**. `solve` starts with a large loop and some of its neighbours, and then adds and removes loops to make the border as small as possible.

The last two ways each end when the best tour has not become shorter for about 50 generations, or when all tours are the same.

**In our run**, this is what the 300 tours looked like:

| After ... | Average tour | Best tour |
|---|---|---|
| step 5 | 2.02% too long | 1.16% too long |
| all good loops at once (6 generations) | 0.52% | 0.22% |
| one good loop after the other (74 generations) | 0.13% | 0.05% |
| single loops with variety | 0.12% | 0.05% |
| blocks of loops | 0.04% | 0.03% |

Wow! After six generations, the *average* tour was better than the best one before. The single loops with variety hardly found anything here, because the two fast ways had done most of the work already. But the blocks then found something again. All of this took about a second.

On average, the tours are now within 0.01% of the best one, so there is not much left to combine. `solve` takes the best one and throws away the others.

## Step 7: Kick it until the time is up

We have one very good tour, and in our run, 8.5 of the 10 seconds were left. What can we do with them? In one sentence: **break a small part of the tour on purpose, repair it, and keep the result if we like it.** This is called a **kick**.

Why should breaking something help? Imagine all tours as a landscape, where the height is the length of the tour. The local search is a ball that rolls downhill and stops in the first valley:

```{image} ../_static/landscape.svg
:alt: A curve with several valleys. A ball is stuck in one of them. A kick pushes it over the next hill, and the local search lets it roll down into a deeper valley
:width: 620px
```

There may be a deeper valley right behind the next hill, but the ball cannot roll uphill. So we kick it over the hill and let it roll again.

Here are three kicks on the same tour. Orange is what the kick breaks, and blue is what the local search repairs:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/slow-kicks.jpg" src="../_static/slow-kicks.mp4" aria-label="Animation: three kicks on the same tour. After the repair, the first leads back to the old tour, the second to a longer one and the third to a shorter one"></video>
```

The first kick leads back to the old tour, the second one to a longer tour, and only the third one to a shorter tour. So most kicks are useless. That is fine, because they are incredibly cheap: in our run, each of the four cores made about 24,000 kicks **per second**.

### How to kick

A kick must not be too weak, otherwise the local search just takes it back. And it must not be too strong, otherwise we destroy our good tour. The classic solution is the **double bridge**. Cut the tour into four parts, and visit them in another order: first 1, then 4, then 3, then 2.

```{image} ../_static/double-bridge.svg
:alt: A circle cut into four stretches. After the double bridge they are visited in the order 1, 4, 3, 2, and each keeps its direction
:width: 480px
```

For example, the tour ABCDEFGH with the parts AB, CD, EF and GH becomes AB–GH–EF–CD. Only four edges are new. But the local search also exchanges up to four edges, so can it not just undo this?

Not in a single move! The double bridge consists of two separate exchanges with two edges each:

```{image} ../_static/half-bridge.svg
:alt: A tour through eight cities. The first exchange of two edges leaves two separate circles. The second exchange of two edges connects them to a single tour again
```

The first one breaks the tour into two circles, and the second one connects them again. Does this not look like step 4, where a chain may continue if it gives several circles? Not quite. A chain always continues at its loose end. Here, the first exchange is complete: its second new edge closes the circle, and there is no loose end left. The second exchange starts at completely different cities, so no chain leads from one to the other. The double bridge is a **blind spot** of our local search. So it takes us to tours that no single chain can reach.

### Keep it local

If we cut the tour at four random places of the map, we get four very long edges, and the local search has a lot to repair. So the four places should be **close together**.

`solve` picks a city. From there, it walks 10 random steps from candidate to candidate, and does this three times, always from the same city. It cuts the tour at this city and at the three places where the walks end. (If a walk ends at a place that we already have, it just goes on a bit.)

```{image} ../_static/kick.svg
:alt: A detail of a tour before the kick, after it with four long edges, and after the repair, which is slightly shorter than before
```

Here, the to-do list of the local search pays off. Only the cities around the cuts are on it, and the rest of the map is not even looked at. The same is true for the tour itself. It is stored as a list, and if we cut it at a few places close together, one part is usually very long and the others are short. `solve` leaves the long one where it is and only rewrites the short ones. That is why a kick is usually so cheap, even on a large map.

Which city does it start from? For half of the kicks, it is a random one. For the other half, `solve` looks at 8 random cities and picks the one where the tour looks worst, i.e., where the way to the next city of the tour costs much more than the way to the best candidate.

### Keep or undo?

After the repair, we compare the new tour to the one before the kick. If it is not longer, we keep it. If it is longer, we undo everything. Right?

Not always! If we only accept improvements, we get stuck again, just a bit later. Sometimes, you have to take one step back to take two steps forward. So if the new tour is longer by *d*, `solve` still keeps it with probability

> exp(−*d* / *T*)

The number *T* is called the **temperature**. It starts high and falls evenly to zero until the time is up. This is known as **simulated annealing**: first explore, then polish.

Let us put in some numbers. In our run, an average edge had length 16, and *T* started at half of that, so at about 8. A tour that is longer by 8 is then kept with probability exp(−1) ≈ 37%, but one that is longer by 40 only with exp(−5) ≈ 0.7%. Halfway through, *T* is 4, and the 37% are down to exp(−2) ≈ 14%. In the end, hardly any longer tour is kept.

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/cooling.jpg" src="../_static/cooling.mp4" aria-label="Animation: the tour changes at one place after another. Its length goes up and down at first and then only falls"></video>
```

How high should *T* be at the start? That depends on how much time there is. `solve` takes 0.1 average edges for each millisecond per city, but at least 0.1 and at most 1. We had 10,000 milliseconds for 2,000 cities, so 5 milliseconds per city, and this gives the 0.5 average edges from above. If you are in a hurry, you should not wander around.

> Note: This means that the time budget is not just a deadline, it also sets the plan. After 10 seconds, a run of 60 seconds is not yet where a run of 10 seconds ends, as it is still exploring.

### Route kicks for clusters

There is one situation where local kicks fail. Imagine that the cities form clusters, like islands. *Within* an island, local kicks do a great job. But *between* the islands, there are only a few long edges, the ferries, and they decide in which order we visit the islands. To repair a bad order, you often have to change several ferries at once. Local kicks hardly ever do that.

So there is a second type of kick that **only touches long edges**, the route kick:

1. Pick a random long edge, and 1 to 3 of the 8 long edges that are closest to it.
2. Remove them and connect the loose ends at random, but such that we get a tour again. Try this 4 times, and take the cheapest version.
3. Repair the tour with the local search, and keep or undo the result as before. Changing a ferry changes the length a lot, so the temperature for this is higher, up to 4 average edges at the start.

```{image} ../_static/route-kick.svg
:alt: 22 clusters. The kick replaces long edges between some of them, and after the repair the clusters are visited in a better order
```

An edge counts as long if, at both of its cities, it is longer than the shortest candidate edge by more than 5 average edges. If there are fewer than two such edges, there are no route kicks. That is usually the case if the cities are spread evenly, as in our run. Otherwise, route kicks get at most 60% of the time.

### All cores at once

Until now, we have kicked a single tour. But we have several cores, and if they all changed the same tour at the same time, they would get in each other's way. So each core gets **its own copy** of the tour and kicks that one.

Now we have four different copies. Should we take the best one and throw away the rest? That would be a waste, because each core has found improvements at different places of the map. But we know how to combine tours! Put two of them on top of each other, and they differ in a few loops. So `solve` starts with the best tour that it has, which may also be the one from before the kicks. Then it takes over every loop from the others that makes it shorter, one after the other, as in step 6.

It does this three times: after one third of the time for kicks, after two thirds, and shortly before the end. Each time, all cores continue with the combined tour.

**In our run**, there was something interesting to see after the first third. The tour from step 6 had length 32,238. The four copies had lengths between 32,283 and 32,350, so *all of them were longer*! That is because the temperature was still high, and many bad changes were accepted. But there were also good changes among them. So `solve` started with the old tour, took over only the good changes, and got a tour of length 32,235. In the end, we got to 32,228.

## The whole run at a glance

| Step | Done after | Length of the best tour | Too long by |
|---|---|---|---|
| 1 to 3. Preparation | 0.09 s | no tour yet | |
| 4. Greedy tour | 0.09 s | 36,302 | 12.6% |
| 4. Local search | 0.09 s | 32,611 | 1.19% |
| 5. 300 tours | 0.33 s | 32,600 | 1.16% |
| 6. Combine them | 1.5 s | 32,238 | 0.03% |
| 7. Kick | 10 s | 32,228 | 0% by definition |

Is 32,228 really the shortest length? We do not know. But `lower_bound` proves that no tour can be shorter than 31,970, so our tour is at most 0.81% too long. [Here](lower-bound.md) you can read how such a proof works.

How the time is split up depends on the number of cities. Here are four single runs:

| Cities | Time budget | Steps 1 to 6 were done after |
|---|---|---|
| 1,000 | 5 s | 0.5 s |
| 2,000 | 10 s | 1.5 s |
| 10,000 | 10 s | not done, so there were no kicks |
| 10,000 | 30 s | 11 s |

If the time is up at any point, `solve` returns the best tour that it has. To be on the safe side, it even builds a quick greedy tour before step 2.

## Conclusion

Let us recap. We have used spanning trees and prices to find out which edges are promising (steps 1 to 3). With these edges, we have built a greedy tour and repaired it by exchanging up to four edges at a time, until we got stuck (step 4). To get out of there, we have made 300 tours with different mistakes, and combined them by swapping loops (steps 5 and 6). And when there was nothing left to combine, we have kicked the best tour, again and again (step 7).

If you want to know more:

- [Where the ideas come from](background.md): is this LKH or EAX, what is each trick worth, and what did not work?
- [Other inputs and speed](variants.md): paths, matrices, one-way streets, and why it is fast
- [How good is a tour?](lower-bound.md): how to prove that no tour can be shorter than a certain length

```{toctree}
:hidden:

background
variants
lower-bound
```
